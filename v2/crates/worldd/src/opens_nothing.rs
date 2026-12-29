//! What an edit puts into a wall without the wall opening for it (#11801): a window is a fact about its wall, its glass is
//! the wall's own opening, so one put where the wall is shut is seen by nobody. The edit goes through as it would; its
//! answer says so, and so does a check's.
//!
//! - **By the wall's boxes alone.** The wall is the nearest thing that holds the window and has boxes (N1's `solids`): a
//!   house's, a fence's, a garden wall's. Each of nine points of the glass, from its sill to its top, is looked at through
//!   the wall's thickness ([`THROUGH`] to either side); while one of them is free, the wall is open there.
//! - **As the whole edit leaves it.** A wall opened in the same edit is open.
//! - **Only what the edit puts, moves or measures anew** is judged; what stood before a shut wall already is not named.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Body, Change, Part};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::solid::{self, Solid};
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::tree::{Handle, Tree};
use sim::ground::scene::{F_SOLIDS, within, xform_to};

pub const OPENS_NOTHING: &str = "souls:opens-nothing";

/// How far to either side of a window's middle its wall is looked for, µm: half a wall, or a window set against one.
const THROUGH: i64 = 100_000;
/// The most windows an answer names.
const NAMED: usize = 4;
const F_MEASURES: [u64; 3] = [
    import_eden::F_WIDTH,
    import_eden::F_HEIGHT,
    import_eden::F_SILL,
];

/// The windows `part` puts, moves or measures anew that the wall round them shuts, on the tree `after` it.
pub fn of(after: &Tree, ground: Id, part: &Part, entries: &Json) -> Vec<Id> {
    let mut touched = BTreeSet::new();
    for e in &part.effects {
        let Body::Changes(all) = &e.body else {
            continue;
        };
        for c in all {
            match &c.change {
                Change::Create { node, .. } | Change::Reparent { node, .. } => {
                    touched.insert(*node);
                }
                Change::Set { node, field, .. } if F_MEASURES.contains(field) => {
                    touched.insert(*node);
                }
                _ => {}
            }
        }
    }
    let shut = |id: &Id| shut(after, *id, ground, entries).unwrap_or(false);
    touched.into_iter().filter(shut).collect()
}

/// Whether `window` is one, and the wall that holds it is shut all over its glass; none where that cannot be read.
fn shut(tree: &Tree, window: Id, ground: Id, entries: &Json) -> Option<bool> {
    let (h, ground) = (tree.handle(window)?, tree.handle(ground)?);
    let n = tree.node(h)?;
    if replica::world_model::plain(n.kind().as_str()) != import_eden::WINDOW {
        return None;
    }
    let boxes = wall(tree, h, ground)?;
    let [wide, high, sill] = measures(n.kind().as_str(), n.fields(), entries)?;
    let at = xform_to(tree, h, ground).ok()?;
    let mut open = false;
    for across in [-wide / 4, 0, wide / 4] {
        for up in [high / 4, high / 2, high - high / 4] {
            let mut free = true;
            for depth in [-THROUGH, -THROUGH / 2, 0, THROUGH / 2, THROUGH] {
                let p = at.point(Vec3::new(across, sill + up, depth)).ok()?;
                free &= !boxes.iter().any(|b| holds(b, p));
            }
            open |= free;
        }
    }
    Some(!open)
}

/// The boxes of the nearest thing with any that holds `h`, on the open ground.
fn wall(tree: &Tree, h: Handle, ground: Handle) -> Option<Vec<Solid>> {
    let mut at = tree.handle(tree.node(h)?.parent()?)?;
    while at != ground {
        let n = tree.node(at)?;
        if n.fields().contains_key(&F_SOLIDS) {
            let x = xform_to(tree, at, ground).ok()?;
            return solid::now(n.fields(), x.pos, x.rot).ok();
        }
        at = tree.handle(n.parent()?)?;
    }
    None
}

/// A window's width, height and sill, µm, at its size: its own, else its entry's bounds, which stand on its foot.
fn measures(kind: &str, fields: &BTreeMap<u64, Value>, entries: &Json) -> Option<[i64; 3]> {
    let own = |f: u64| match fields.get(&f) {
        Some(Value::Uint(mm)) => i64::try_from(*mm).ok()?.checked_mul(1_000),
        _ => None,
    };
    let scale = match fields.get(&replica::tree::F_SCALE) {
        Some(Value::Uint(ppm)) => i64::try_from(*ppm).ok()?,
        _ => 1_000_000,
    };
    let [w, h, sill] = F_MEASURES.map(own);
    let bound = |k: usize| {
        let entry = entries.get(import_eden::entry_name(kind, fields))?;
        let mm = entry.get("geometry")?.get("bounds_mm")?.arr()?.get(k)?;
        match mm {
            Json::Int(mm) => i64::try_from(*mm).ok()?.checked_mul(1_000),
            _ => None,
        }
    };
    let sized = |um: i64| um.checked_mul(scale).map(|v| v / 1_000_000);
    Some([
        sized(w.or_else(|| bound(0))?)?,
        sized(h.or_else(|| bound(1))?)?,
        sized(sill.unwrap_or(0))?,
    ])
}

fn holds(b: &Solid, p: Vec3) -> bool {
    (b.y0..b.y1).contains(&p.y) && within(&b.ring, [p.x, p.z], 0)
}

/// `shut` ([`of`]) in words, for an edit's answer: each by its id, or a new one by where it stands on the open `ground`, for
/// its id is minted as the edit is written and a check writes none; `hidden` ones are only counted.
pub fn said(
    shut: &[Id],
    (before, after): (&Tree, &Tree),
    ground: Id,
    hidden: &dyn Fn(Id) -> bool,
) -> Option<(&'static str, String)> {
    let mut words: Vec<String> = Vec::new();
    for id in shut.iter().filter(|id| !hidden(**id)).take(NAMED) {
        let h = after.handle(*id)?;
        let n = after.node(h)?;
        let on = after.handle(ground);
        let at = on.and_then(|on| xform_to(after, h, on).ok());
        let kind = crate::edit_places::kind_in_words(n.kind().as_str());
        let m = crate::edit_places::metres;
        words.push(match (before.handle(*id), at) {
            (Some(_), _) => format!("the {kind} {}", replica::world_model::show(*id)),
            (None, Some(at)) => {
                format!("the new {kind} at ({}, {}) m", m(at.pos.x), m(at.pos.z))
            }
            (None, None) => format!("the new {kind}"),
        });
    }
    let more = shut.len() - words.len();
    match (more, words.is_empty()) {
        (0, _) => {}
        (n, false) => words.push(format!("{n} more")),
        (1, true) => words.push("a thing not everyone may see".to_owned()),
        (n, true) => words.push(format!("{n} things not everyone may see")),
    }
    let last = words.pop()?;
    let (all, verb) = match words.is_empty() {
        true => (last, "opens"),
        false => (format!("{} and {last}", words.join(", ")), "open"),
    };
    let words = format!(
        "{all} {verb} nothing: the wall there is shut; next: open the wall there, or leave it"
    );
    Some((OPENS_NOTHING, replica::intents::answer_detail(&words)?))
}
