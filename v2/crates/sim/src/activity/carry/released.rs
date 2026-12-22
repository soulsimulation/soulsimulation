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
        self.released = self.released_box(tree, entries, heading).map(Box::new);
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
            || (half.x % 1000 == 0 && half.z % 1000 == 0)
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
}
