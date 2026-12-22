//! A completed search can outlive a distant edit (#9342). During a turn, note the parts of
//! each input that the predicates consulted. Preserve the first version of each such input.
//! If any subsequent read differs there, finish the existing scan but never reuse its answer.
//! Comparing just the first and last tick would miss an obstacle added and then removed.

use super::*;
use replica::kinds::sizes::Size;
use sim::mover::{Surface, WalkPatch};
use std::cell::Cell;

type Area = [i64; 4];
type FrameState = (Option<Id>, Option<u64>, Option<replica::tree::Place>);
type Obstacle = (Id, bool, usize, BoxAt);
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

// Never accept a prefix. In a dense scene finish the scan normally without keeping
// its result. On growth, prove the entire previous area before taking the union.
const MAX_BOXES: usize = 1024;

fn extend<T: Copy + PartialEq, I: Iterator<Item = T>>(
    old: &mut Vec<T>,
    region: &mut Region,
    next: Region,
    now: impl Fn(Area) -> I,
) -> bool {
    if let Some(b) = region.0
        && now(b).ne(old.iter().copied())
    {
        return false;
    }
    let before = region.0;
    region.merge(next);
    if before != region.0 {
        *old = now(region.0.unwrap()).take(MAX_BOXES + 1).collect();
        if old.len() > MAX_BOXES {
            return false;
        }
    }
    true
}

#[derive(Default)]
pub(super) struct Evidence {
    request: Option<Request>,
    area: Areas,
    surfaces: Vec<(Size, WalkPatch)>,
    bearing: Vec<BoxAt>,
    sweep: Vec<BoxAt>,
    installed: Vec<BoxAt>,
    things: Vec<Obstacle>,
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
    pub fn invalidate(&mut self) {
        *self = Self {
            mixed: true,
            ..Self::default()
        };
    }

    pub fn finish(&mut self, c: &Current<'_, '_>, same_pose: bool) {
        let area = c.world.record.0.take().expect("search began");
        if self.mixed {
            return;
        }
        if area.uncertain || !same_pose || !self.agrees(c, area) {
            self.invalidate();
            return;
        }
        self.area.ground.merge(area.ground);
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
            let _m = source(0);
            for (i, &(size, _)) in c.request.sizes.iter().enumerate() {
                let Some(size) = size else {
                    return false;
                };
                if c.request.sizes[..i].iter().any(|(s, _)| *s == Some(size)) {
                    continue;
                }
                let Some(now) = (w.surface)(size) else {
                    return false;
                };
                let patch = match self.surfaces.iter_mut().find(|(k, _)| *k == size) {
                    Some((_, old)) => old,
                    None => {
                        self.surfaces.push((size, WalkPatch::default()));
                        &mut self.surfaces.last_mut().unwrap().1
                    }
                };
                if !patch.observe(now, b) {
                    return false;
                }
            }
        }
        if a.installed.0.is_some() {
            let _m = source(1);
            let Some(now) = (w.installed)(c.tree) else {
                return false;
            };
            if !extend(
                &mut self.installed,
                &mut self.area.installed,
                a.installed,
                |b| now.in_cells(b),
            ) {
                return false;
            }
        }
        if a.bearing.0.is_some() || a.sweep.0.is_some() {
            let _m = source(2);
            let Some(now) = (w.fixed)(c.tree) else {
                return false;
            };
            if a.bearing.0.is_some()
                && !extend(&mut self.bearing, &mut self.area.bearing, a.bearing, |b| {
                    now.in_cells(b)
                })
            {
                return false;
            }
            if a.sweep.0.is_some() {
                let floor = now.seen_from(w.floor);
                if !extend(&mut self.sweep, &mut self.area.sweep, a.sweep, |b| {
                    floor.in_cells(b)
                }) {
                    return false;
                }
            }
        }
        if a.site_boxes {
            let _m = source(3);
            let Some(now) = (c.site_boxes)() else {
                return false;
            };
            if now.len() > MAX_BOXES || *self.site_boxes.get_or_insert_with(|| now.clone()) != now {
                return false;
            }
        }
        if a.loose.0.is_some() {
            let _m = source(4);
            // A change outside the walk can still make a multi-box object movable or fill its first slot.
            let current = (c.things)();
            return extend(&mut self.things, &mut self.area.loose, a.loose, |b| {
                current.iter().flat_map(move |t| {
                    t.boxes
                        .quads
                        .iter()
                        .copied()
                        .zip(t.boxes.heights.iter().copied())
                        .filter(move |(q, _)| {
                            (0..2).all(|i| {
                                q.iter().any(|p| p[i] >= b[i]) && q.iter().any(|p| p[i] <= b[i + 2])
                            })
                        })
                        .map(move |v| (t.id, t.loose, filled(c.tree, t.id), v))
                })
            });
        }
        true
    }
}

#[test]
fn i9342_extension_preserves_the_old_reads_or_abandons_reuse() {
    let mut items = Vec::new();
    let mut area = Region::default();
    let left = Region(Some([-1, 0, 0, 0]));
    let right = Region(Some([1, 0, 2, 0]));
    assert!(extend(&mut items, &mut area, left, |b| b[0]..=b[2]));
    assert!(!extend(&mut items, &mut area, right, |b| 0..=b[2]));
    assert!(extend(&mut items, &mut area, right, |b| b[0]..=b[2]));
    assert_eq!(items, [-1, 0, 1, 2]);
    assert!(!extend(
        &mut items,
        &mut area,
        Region(Some([2, 0, MAX_BOXES as i64, 0])),
        |b| b[0]..=b[2]
    ));
}

thread_local! {
    static TIMES:Cell<[(usize,u128);8]>=const{Cell::new([(0,0);8])};
    pub(crate) static LATE:bool=std::env::var("WHEN").as_deref()==Ok("late");
}
pub(crate) struct Phase(usize, std::time::Instant);
pub(crate) fn source(k: usize) -> Phase {
    Phase(k, std::time::Instant::now())
}
impl Drop for Phase {
    fn drop(&mut self) {
        let ns = self.1.elapsed().as_nanos();
        TIMES.with(|times| {
            let mut t = times.get();
            t[self.0].0 += 1;
            t[self.0].1 += ns;
            times.set(t);
        });
    }
}
pub(crate) fn report() {
    TIMES.with(|times| {
        let t = times.replace([(0, 0); 8]);
        if t.iter().any(|u| u.0 > 0) {
            eprintln!("PHASE {t:?}");
        }
    });
}
