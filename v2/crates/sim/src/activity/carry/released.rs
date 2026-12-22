//! #9377. A box derived from bounds has whole-millimetre half-sides
//! in the scene. For an odd side the held material can still bridge a gap
//! that the released box will miss. Keep both checks, in the same frame.
use super::*;
use replica::encode::Value;
use replica::kinds::solid::{F_SOLIDS, now};

#[derive(Clone, Debug)]
pub(super) struct BoxAtRest {
    kind: String,
    fields: BTreeMap<u64, Value>,
}

impl Carry {
    /// Only recover the single bounds box the entry would supply today,
    /// and only when that exact row is already present on the load.
    pub fn check_released_box(&mut self, tree: &Tree, entries: &Json, heading: Quat) {
        self.released = if self.rounded_sides() {
            self.released_box(tree, entries, heading).map(Box::new)
        } else {
            None
        };
    }

    fn rounded_sides(&self) -> bool {
        let half = self.load.half;
        half.x % 1000 != 0 || half.z % 1000 != 0
    }

    fn released_box(&self, tree: &Tree, entries: &Json, heading: Quat) -> Option<BoxAtRest> {
        let node = tree.node(tree.handle(self.board)?)?;
        let kind = node.kind().as_str();
        let row = node.fields().get(&F_SOLIDS)?;
        let exact = replica::kinds::defined::entry_named(tree, kind);
        let entry = exact.as_ref().or_else(|| {
            entries
                .obj()?
                .iter()
                .map(|(_, e)| e)
                .find(|e| e.get("kind").and_then(Json::str) == Some(plain(kind)))
        })?;
        self.match_released_box(kind, entry, row, heading)
    }

    pub(super) fn match_released_box(
        &self,
        kind: &str,
        entry: &Json,
        row: &Value,
        heading: Quat,
    ) -> Option<BoxAtRest> {
        let half = self.load.half;
        let [_, x, _, z] = heading.then(self.load.turn).ok()?.parts();
        if !matches!(heading.parts(), [_, 0, _, 0]) {
            return None;
        }
        if half.x < 1000
            || half.z < 1000
            || half.y <= 0
            || x != 0
            || z != 0
            || self.load.rest != half.y
        {
            return None;
        }
        if entry.get("geometry")?.get("solids_mm").is_some()
            || Load::of(entry).ok()?.half != half
            || crate::ground::scene::solids_for_entry(entry).ok()?? != *row
        {
            return None;
        }
        Some(BoxAtRest {
            kind: kind.to_owned(),
            fields: BTreeMap::from([(F_SOLIDS, row.clone())]),
        })
    }

    /// Never discard a previously required proof just because the field
    /// changed or disappeared between admission and the prepared write.
    pub fn check_box_current(&self, tree: &Tree) -> R<()> {
        let Some(b) = &self.released else {
            return Ok(());
        };
        if tree
            .handle(self.board)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| {
                n.kind().as_str() == b.kind && n.fields().get(&F_SOLIDS) == b.fields.get(&F_SOLIDS)
            })
        {
            return Ok(());
        }
        refuse(
            UNBALANCED,
            "the load's solid changed. Restore it before release",
        )
    }

    pub(super) fn box_borne(&self, fixed: &Fixed, top: i64, (p, q): (Vec3, Quat)) -> bool {
        let Some(b) = &self.released else { return true };
        let Ok((at, turn)) = self.load.resting(Vec3::new(p.x, top, p.z), q) else {
            return false;
        };
        let Ok(boxes) = now(&b.fields, at, turn) else {
            return false;
        };
        let [s] = boxes.as_slice() else { return false };
        s.y0 == top && s.y1 == top + 2 * self.load.rest && borne_at_top(fixed, top, s.ring)
    }

    /// A reduced set of hands needs an actual continuous contact. A
    /// tilted collision envelope or an opening in an authored load cannot
    /// supply that proof. Use the registered material in the live frame,
    /// including its slightly smaller outline at release.
    pub fn on_seated_material(
        &self,
        tree: &Tree,
        entries: &Json,
        seats: &Fixed,
        source: impl Fn(usize) -> Option<Id>,
    ) -> bool {
        self.seated_material(tree, entries, seats, source)
            .unwrap_or(false)
    }

    fn seated_material(
        &self,
        tree: &Tree,
        entries: &Json,
        seats: &Fixed,
        source: impl Fn(usize) -> Option<Id>,
    ) -> Option<bool> {
        let h = self.hoist?;
        // Even sides need no extra check on an ordinary landing. Only
        // here, establish the same identity before letting go of a grip.
        let exact;
        let b = if self.rounded_sides() {
            self.released.as_deref()?
        } else {
            exact = self.released_box(tree, entries, h.at.1)?;
            &exact
        };
        let ground = tree.handle(self.ground)?;
        let load = tree.node(tree.handle(self.board)?)?;
        let held = load.place()?;
        if load.parent() != Some(self.activity)
            || load.slot() != Some(SLOT)
            || h.at.1 != h.to.1
            || h.at.0.y != h.to.0.y
            || self.check_box_current(tree).is_err()
        {
            return None;
        }
        let face = |(p, q): (Vec3, Quat)| {
            let at = p.plus(q.rotate(held.position).ok()?).ok()?;
            let rotation = q.then(held.orientation).ok()?;
            if !matches!(rotation.parts(), [_, 0, _, 0]) {
                return None;
            }
            now(&b.fields, at, rotation).ok()?.pop()
        };
        let start = face(h.at)?;
        let end = face(h.to)?;
        let top = end.y0;
        let full = level_outline(&self.load, h.to).ok()??;
        let (place, turn) = self
            .load
            .resting(Vec3::new(h.to.0.x, top, h.to.0.z), h.to.1)
            .ok()?;
        if top == 0
            || start.y0 != top
            || top != h.to.0.y + self.load.above - self.load.rest
            || now(&b.fields, place, turn).ok()?.pop()? != end
        {
            return None;
        }
        // Only seated parts by this endpoint can bear it continuously
        // or balance it at transfer. Re-read their level boxes by node.
        let mut seen = std::collections::BTreeSet::new();
        let mut resting = Vec::new();
        let mut heights = Vec::new();
        let mut through = false;
        for k in seats.near(bounds(&full)) {
            let id = source(k)?;
            if !seen.insert(id) {
                continue;
            }
            let handle = tree.handle(id)?;
            let node = tree.node(handle)?;
            if node.slot().is_none() || carried(tree, handle) {
                continue;
            }
            let x = xform_to(tree, handle, ground).ok()?;
            for s in contacts(node.fields(), x, top, &full)? {
                through |= overlap(&start.ring, &s.ring) && overlap(&end.ring, &s.ring);
                resting.push(s.ring);
                heights.push([s.y0, s.y1]);
            }
        }
        let supports = Fixed::with_heights(resting, heights);
        Some(
            through && borne_at_top(&supports, top, end.ring) && borne_at_top(&supports, top, full),
        )
    }
}

/// A projected top of a tilted part supplies no proof. A seat with no
/// recorded material likewise supplies none, even if a kind has bounds.
fn contacts(
    fields: &BTreeMap<u64, Value>,
    x: Xform,
    top: i64,
    full: &Quad,
) -> Option<Vec<replica::kinds::solid::Solid>> {
    if !matches!(x.rot.parts(), [_, 0, _, 0]) {
        return Some(Vec::new());
    }
    let mut boxes = now(fields, x.pos, x.rot).ok()?;
    boxes.retain(|s| s.y1 == top && s.y0 < top && overlap(full, &s.ring));
    Some(boxes)
}

/// Material shared by a feed and its possible interrupted returns.
/// The contact rows are individual level boxes in the carry's ground
/// frame, with no top inferred from a projected or absent solid.
pub struct SlideContact {
    load: Load,
    row: BoxAtRest,
    in_slot: (Vec3, Quat),
    floor: i64,
    tops: Fixed,
    scene: Fixed,
}

impl Carry {
    #[allow(clippy::too_many_arguments)]
    pub fn slide_contact(
        &self,
        tree: &Tree,
        entries: &Json,
        floor: i64,
        at: (Vec3, Quat),
        scene: &Fixed,
        origins: &[Option<Id>],
    ) -> Option<SlideContact> {
        if scene.quads.len() > 512 || scene.quads.len() != origins.len() {
            return None;
        }
        let load = self.load.at_height(at.0.y, floor);
        let top = at.0.y + load.above - load.rest;
        let part = tree.node(tree.handle(self.board)?)?;
        if part.parent() != Some(self.activity) || part.slot() != Some(SLOT) || top <= floor {
            return None;
        }
        let held = part.place()?;
        let ground = tree.handle(self.ground)?;
        let row = self.released_box(tree, entries, at.1)?;
        let mut rings = Vec::new();
        let mut heights = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for &id in origins.iter().flatten() {
            if !seen.insert(id) {
                continue;
            }
            let h = tree.handle(id)?;
            let n = tree.node(h)?;
            if n.slot().is_none() || carried(tree, h) {
                continue;
            }
            let x = xform_to(tree, h, ground).ok()?;
            if !matches!(x.rot.parts(), [_, 0, _, 0]) {
                continue;
            }
            for s in now(n.fields(), x.pos, x.rot).ok()? {
                if s.y0 < s.y1 && s.y1 == top {
                    if rings.len() == 64 {
                        return None;
                    }
                    rings.push(s.ring);
                    heights.push([s.y0, s.y1]);
                }
            }
        }
        Some(SlideContact {
            load,
            row,
            in_slot: (held.position, held.orientation),
            floor,
            tops: Fixed::with_heights(rings, heights),
            scene: scene.seen_from(floor).into_owned(),
        })
    }
}

impl SlideContact {
    fn face(&self, (p, q): (Vec3, Quat)) -> Option<Quad> {
        let at = p.plus(q.rotate(self.in_slot.0).ok()?).ok()?;
        let rot = q.then(self.in_slot.1).ok()?;
        if !matches!(rot.parts(), [_, 0, _, 0]) {
            return None;
        }
        let current = now(&self.row.fields, at, rot).ok()?.pop()?;
        let low = p.y + self.load.above - self.load.rest;
        if current.y0 != low || current.y1 != low + 2 * self.load.rest {
            return None;
        }
        let (placed, turn) = self.load.resting(Vec3::new(p.x, low, p.z), q).ok()?;
        if now(&self.row.fields, placed, turn).ok()?.pop()? != current {
            return None;
        }
        Some(current.ring)
    }

    pub fn stable(&self, at: (Vec3, Quat)) -> bool {
        let Some(ring) = self.face(at) else {
            return false;
        };
        let Ok(Some(full)) = level_outline(&self.load, at) else {
            return false;
        };
        let top = at.0.y + self.load.above - self.load.rest;
        borne_at_top(&self.tops, top, full)
            && borne_at_top(&self.tops, top, ring)
            && borne_at_top(&self.scene, top - self.floor, full)
            && borne_at_top(&self.scene, top - self.floor, ring)
    }

    pub fn axis(&self, at: (Vec3, Quat)) -> Option<([i64; 2], Quad)> {
        let face = self.face(at)?;
        let nearest = *self
            .tops
            .quads
            .iter()
            .filter(|r| overlap(r, &face))
            .min_by_key(|r| {
                let [x, z] = r.iter().fold([0i128; 2], |[x, z], p| {
                    [
                        x + i128::from(p[0]) - i128::from(at.0.x),
                        z + i128::from(p[1]) - i128::from(at.0.z),
                    ]
                });
                x * x + z * z
            })?;
        Some((
            self.load
                .lies_along(at.1.then(self.load.turn).ok()?)
                .ok()??,
            nearest,
        ))
    }

    /// Same heading and height throughout. A convex top touching at
    /// both ends bears the entire translation. Sweep all four edges.
    pub fn through(&self, at: (Vec3, Quat), goal: (Vec3, Quat)) -> bool {
        if goal.1 != at.1 || goal.0.y != at.0.y || !self.stable(goal) {
            return false;
        }
        let (Some(a), Some(b)) = (self.face(at), self.face(goal)) else {
            return false;
        };
        if !self
            .tops
            .quads
            .iter()
            .any(|q| overlap(&a, q) && overlap(&b, q))
        {
            return false;
        }
        let (Ok(Some(start)), Ok(Some(end))) = (
            level_outline(&self.load, at),
            level_outline(&self.load, goal),
        ) else {
            return false;
        };
        let Ok((_, band)) = self.load.as_held() else {
            return false;
        };
        let clear = self.scene.slide_clear(start, band);
        let dx = i128::from(goal.0.x) - i128::from(at.0.x);
        let dz = i128::from(goal.0.z) - i128::from(at.0.z);
        clear(&end)
            && (0..4).all(|i| {
                let j = (i + 1) % 4;
                i128::from(start[j][0] - start[i][0]) * dz
                    == i128::from(start[j][1] - start[i][1]) * dx
                    || clear(&[start[i], start[j], end[j], end[i]])
            })
    }
}

#[cfg(test)]
#[test]
fn i9352_projection_and_open_space_do_not_bear_a_return() {
    let q = [
        [-10000, -10000],
        [10000, -10000],
        [10000, 10000],
        [-10000, 10000],
    ];
    let row = |cx: u64| Value::Array([cx, 0, 100, 100, 0, 0, 50].map(Value::Uint).to_vec());
    let fields = |rows| BTreeMap::from([(F_SOLIDS, Value::Array(rows))]);
    let level = Xform::IDENTITY;
    let test = |f: &BTreeMap<u64, Value>| contacts(f, level, 50000, &q).unwrap().len();
    assert_eq!(test(&BTreeMap::new()), 0);
    assert_eq!(test(&fields(vec![])), 0);
    assert_eq!(test(&fields(vec![row(111), row(300)])), 0);
    let solid = fields(vec![row(0)]);
    assert_eq!(test(&solid), 1);
    let tilt = Xform {
        rot: Quat::new(929_887_697, 309_962_566, 309_962_566, 309_962_566).unwrap(),
        ..level
    };
    let projected = now(&solid, tilt.pos, tilt.rot).unwrap().pop().unwrap();
    assert!(overlap(&q, &projected.ring));
    assert!(contacts(&solid, tilt, projected.y1, &q).unwrap().is_empty());
}
