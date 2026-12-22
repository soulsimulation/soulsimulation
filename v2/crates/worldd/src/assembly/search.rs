//! A completed search can outlive a distant edit (#9342). During a turn, note the parts of
//! each input that the predicates consulted. Preserve the first version of each such input.
//! If any subsequent read differs there, finish the existing scan but never reuse its answer.
//! Comparing just the first and last tick would miss an obstacle added and then removed.

use super::*;
use replica::kinds::sizes::Size;
use sim::mover::Surface;
use std::cell::Cell;

type Area = [i64; 4];
type FrameState = (Option<Id>, Option<u64>, Option<replica::tree::Place>);
type Obstacle = (Id, bool, usize, Vec<BoxAt>);
type BoxAt = ([[i64; 2]; 4], [i64; 2]);

#[derive(Clone, Copy, Debug, Default)]
struct Region(Option<Area>);

impl Region {
    fn include(&mut self, [x, z]: [i64; 2]) {
        let b = self.0.get_or_insert([x, z, x, z]);
        *b = [x.min(b[0]), z.min(b[1]), x.max(b[2]), z.max(b[3])];
    }

    fn merge(&mut self, other: Self) {
        if let Some([x, z, u, v]) = other.0 {
            self.include([x, z]);
            self.include([u, v]);
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
struct Areas {
    ground: Region,
    installed: Region,
    sweep: Region,
    bearing: Region,
    loose: Region,
    site_boxes: bool,
    uncertain: bool,
}

#[derive(Default)]
pub(crate) struct Recording(Cell<Option<Areas>>);

impl Recording {
    fn note(&self, f: impl FnOnce(&mut Areas)) {
        if let Some(mut a) = self.0.take() {
            f(&mut a);
            self.0.set(Some(a));
        }
    }

    // Every interpolated point lies between the endpoints on each axis.
    pub(crate) fn walk(&self, a: Vec3, b: Vec3, radius: Option<i64>) {
        self.note(|areas| {
            for p in [a, b] {
                if let Some(r) = radius {
                    for d in [-r, r] {
                        areas
                            .installed
                            .include([p.x.saturating_add(d), p.z.saturating_add(d)]);
                    }
                } else {
                    areas.ground.include([p.x, p.z]);
                }
            }
        });
    }

    pub(crate) fn load(&self, load: &Load, floor: i64, a: (Vec3, Quat), b: Option<(Vec3, Quat)>) {
        self.note(|areas| {
            let region = if let Some(end) = b {
                // node_way retains an equal turn. A rotating sweep would need its interior samples too.
                if a.1 != end.1 {
                    areas.uncertain = true;
                    return;
                }
                &mut areas.sweep
            } else {
                &mut areas.bearing
            };
            for pose in std::iter::once(a).chain(b) {
                let Ok((q, _)) = sim::activity::carry::outline_at(load, pose, floor) else {
                    areas.uncertain = true;
                    return;
                };
                for p in q {
                    region.include(p);
                }
            }
        });
    }

    pub(super) fn site_boxes(&self) {
        self.note(|a| a.site_boxes = true);
    }

    pub(super) fn obstacle(&self, why: &Unfed, feed: &Feed<Tree>) {
        self.note(|areas| match *why {
            Unfed::Walk(body, a, b) => {
                let r = ((feed.radius)(body) + sim::ground::CUT_ROOM) * 1000 + BOX_STEP / 2 + 1;
                for p in [a, b] {
                    for d in [-r, r] {
                        areas
                            .loose
                            .include([p.x.saturating_add(d), p.z.saturating_add(d)]);
                    }
                }
            }
            // A refused load leg can name a different pair of poses from the sweep it tried.
            Unfed::Load(_) => areas.uncertain = true,
        });
    }
}

pub(crate) struct World<'a> {
    pub record: &'a Recording,
    pub load: Load,
    pub floor: i64,
    pub sizes: &'a dyn Fn(Id) -> (Option<Size>, bool),
    pub surface: &'a dyn Fn(Size) -> Option<&'a Surface>,
    pub fixed: &'a dyn Fn(&Tree) -> Option<&'a Fixed>,
    pub installed: &'a dyn Fn(&Tree) -> Option<&'a Fixed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Request {
    pub ground: Id,
    pub parent: Option<Id>,
    pub rests: bool,
    pub joins: Vec<Id>,
    pub members: Vec<replica::activity::Member>,
    pub grips: Vec<crate::held_way::Grip>,
    pub apart: Vec<crate::held_way::Stands>,
    pub load: Load,
    pub floor: i64,
    pub sizes: Vec<(Option<Size>, bool)>,
    pub kinds: (String, String),
    pub frames: [Option<FrameState>; 2],
    pub placement: (Vec3, Quat),
}

pub(super) struct Current<'a, 'w> {
    pub world: &'a World<'w>,
    pub tree: &'a Tree,
    pub request: Request,
    pub things: &'a dyn Fn() -> &'a Vec<AtRest>,
    pub site_boxes: &'a dyn Fn() -> Option<Vec<BoxAt>>,
}

impl Current<'_, '_> {
    pub fn begin(&self) {
        self.world.record.0.set(Some(Areas::default()));
    }
}

// Retain the cut by shared handle. No surface or tree is rebuilt for a search.
#[derive(Default)]
pub(super) struct Evidence {
    request: Option<Request>,
    area: Areas,
    surfaces: Vec<(Size, Surface)>,
    fixed: Option<Fixed>,
    installed: Option<Fixed>,
    things: Option<Vec<Obstacle>>,
    site_boxes: Option<Vec<BoxAt>>,
    mixed: bool,
}

impl std::fmt::Debug for Evidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evidence")
            .field("area", &self.area)
            .field("mixed", &self.mixed)
            .finish_non_exhaustive()
    }
}

impl Evidence {
    pub fn volumes(&self) -> [usize; 4] {
        let fixed = |f: &Option<Fixed>| f.as_ref().map_or(0, |x| x.quads.len());
        [
            self.surfaces.len(),
            fixed(&self.fixed),
            fixed(&self.installed),
            self.things.iter().flatten().map(|t| t.3.len()).sum(),
        ]
    }

    pub fn measure(self) -> [usize; 6] {
        let now = crate::COUNTS.get().unwrap();
        let (a, b) = now();
        drop(self.surfaces);
        let (c, d) = now();
        drop(self.fixed);
        let (e, f) = now();
        drop(self.installed);
        let (g, h) = now();
        drop(self.things);
        let (i, j) = now();
        drop((self.request, self.site_boxes));
        let (k, l) = now();
        [
            (a + d - b).saturating_sub(c),
            (c + f - d).saturating_sub(e),
            (e + h - f).saturating_sub(g),
            (g + j - h).saturating_sub(i),
            (i + l - j).saturating_sub(k),
            l - b,
        ]
    }
    pub fn invalidate(&mut self) {
        self.mixed = true;
    }

    pub fn finish(&mut self, c: &Current<'_, '_>, same_pose: bool) {
        let area = c.world.record.0.take().expect("search began");
        if self.mixed {
            return;
        }
        if area.uncertain || !same_pose || !self.agrees(c, area) {
            self.mixed = true;
            return;
        }
        self.area.ground.merge(area.ground);
        self.area.installed.merge(area.installed);
        self.area.sweep.merge(area.sweep);
        self.area.bearing.merge(area.bearing);
        self.area.loose.merge(area.loose);
        self.area.site_boxes |= area.site_boxes;
    }

    pub fn reusable(&mut self, c: &Current<'_, '_>) -> bool {
        !self.mixed && self.agrees(c, self.area)
    }

    fn agrees(&mut self, c: &Current<'_, '_>, a: Areas) -> bool {
        let w = c.world;
        if *self.request.get_or_insert_with(|| c.request.clone()) != c.request {
            return false;
        }
        if let Some(b) = a.ground.0 {
            for &(size, _) in &c.request.sizes {
                let Some(size) = size else {
                    return false;
                };
                let Some(now) = (w.surface)(size) else {
                    return false;
                };
                if let Some((_, old)) = self.surfaces.iter().find(|(k, _)| *k == size) {
                    if !old.same_holds_in(now, b) {
                        return false;
                    }
                } else {
                    self.surfaces.push((size, now.clone()));
                }
            }
        }
        if let Some(b) = a.installed.0 {
            let Some(now) = (w.installed)(c.tree) else {
                return false;
            };
            if self
                .installed
                .get_or_insert_with(|| now.clone())
                .in_cells(b)
                .ne(now.in_cells(b))
            {
                return false;
            }
        }
        if a.bearing.0.is_some() || a.sweep.0.is_some() {
            let Some(now) = (w.fixed)(c.tree) else {
                return false;
            };
            let old = self.fixed.get_or_insert_with(|| now.clone());
            if let Some(b) = a.bearing.0
                && old.in_cells(b).ne(now.in_cells(b))
            {
                return false;
            }
            if let Some(b) = a.sweep.0
                && old
                    .seen_from(w.floor)
                    .in_cells(b)
                    .ne(now.seen_from(w.floor).in_cells(b))
            {
                return false;
            }
        }
        if a.site_boxes {
            let Some(now) = (c.site_boxes)() else {
                return false;
            };
            if *self.site_boxes.get_or_insert_with(|| now.clone()) != now {
                return false;
            }
        }
        if let Some(b) = a.loose.0 {
            // Save full object identity and classification. A change outside the walk can
            // still make a multi-box object movable or fill its first slot.
            let current = (c.things)();
            let old = self.things.get_or_insert_with(|| {
                current
                    .iter()
                    .map(|t| {
                        (
                            t.id,
                            t.loose,
                            filled(c.tree, t.id),
                            t.boxes
                                .quads
                                .iter()
                                .copied()
                                .zip(t.boxes.heights.iter().copied())
                                .collect(),
                        )
                    })
                    .collect()
            });
            let meets = |(q, _): &BoxAt| {
                (0..2).all(|i| q.iter().any(|p| p[i] >= b[i]) && q.iter().any(|p| p[i] <= b[i + 2]))
            };
            let before = old.iter().flat_map(|(id, loose, n, boxes)| {
                boxes
                    .iter()
                    .copied()
                    .filter(meets)
                    .map(move |v| (*id, *loose, *n, v))
            });
            let after = current.iter().flat_map(|t| {
                t.boxes
                    .quads
                    .iter()
                    .copied()
                    .zip(t.boxes.heights.iter().copied())
                    .filter(meets)
                    .map(move |v| (t.id, t.loose, filled(c.tree, t.id), v))
            });
            if before.ne(after) {
                return false;
            }
        }
        true
    }
}
