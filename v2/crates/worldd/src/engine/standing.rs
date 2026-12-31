//! #11384: a thing somebody put down gets, at the next start, the boxes its kind's entry lists by now, and a ride the
//! places its riders sit at.
//!
//! What is put down is given its boxes once ([`crate::buildsafe::stand_as_kinds`]). Of a kind whose entry lists none that
//! is one box of its size, and it keeps that when a later release lists the real ones: nobody got on a big wheel that
//! stood already, as its boarding place lay in the box. So at a start, and only then, one that has exactly the box of its
//! size gets the real ones. What the world was laid out with keeps its own, which its facts gave it.
//!
//! So does a low thing (#11397): it was given one box as high as its highest part, a mat's pillow, a road's kerb, and is
//! given one as high as most of it is drawn since then (#11395). One that has exactly the old box gets the new ones.
//!
//! A ride's places go in only together with its boxes: one whose boxes were right already keeps the rows it has.
//!
//! No thing and no Soul moves for it. A thing keeps what it has, and the next start tries again, when a real box would
//! come nearer to a Soul, to a place where somebody sits or lies or to another thing than its old box was; when something
//! stands on top of its old box and the real ones have no top at that very height there; and, of a ride whose places
//! move, when a Soul is in one of them.
use super::penetration::intersects;
use super::*;
use replica::kinds::defined;
use replica::kinds::sizes::Size;
use replica::kinds::solid::{F_SOLIDS, Solid, now as boxes_of};
use replica::pose::Support;
use sim::ground::scene::{
    F_LINE, F_OPEN_DOOR_LINK, F_OUTLINE, F_SLOTS, F_UNDER_OPEN, FLOOR, GROUND, PLACE, ROOM, Room,
    WINDOW, Xform, carried, within, xform_to,
};

/// How far a foot may be off the top it stands on, µm.
const ON_TOP: i64 = 50_000;

/// How far from its boxes and its foot a thing may matter to another, µm: more than the widest body takes.
const NEAR: i64 = 2_000_000;

/// How many of those that keep what they have a start names.
const NAMED: usize = 5;

/// The things that keep the box they have, and why.
type Kept = Vec<(Id, &'static str)>;

/// The least and the most of x, then of z, µm.
type Extent = [i64; 4];

/// A thing that has the box of its size though its entry lists real ones, or the one of its highest part though it is low.
pub(super) struct Outdated {
    id: Id,
    /// The boxes its entry lists.
    boxes: Value,
    /// Whether its entry says that the ground under it is open, which it does not say itself.
    open: bool,
    /// Its slots field with the places of its riders as its entry has them, where they differ.
    rows: Option<Value>,
}

/// One of these where it stands: the box it has and those its entry lists, in the frame of its `ground`.
struct Asked {
    of: Outdated,
    ground: Id,
    was: Vec<Solid>,
    real: Vec<Solid>,
    extent: Extent,
}

/// Something that stands on the ground, read in the ground's frame.
struct Stands {
    id: Id,
    /// Its foot, a body's on what it stands or floats over: none of what is laid along a line or over an area, whose node
    /// is not where it lies.
    foot: Option<Vec3>,
    boxes: Vec<Solid>,
    /// Where somebody sits or lies in it.
    places: Vec<Vec3>,
    extent: Extent,
    /// The things that hold it in a slot, itself first: the boxes of none of these are in its way.
    held_by: Vec<Id>,
    body: bool,
    /// The leaf of a door, which its doorway speaks for.
    leaf: bool,
}

/// The boxes a thing of `entry` was given while the entry listed none, as a creator's place and a form that makes one
/// gave them.
fn of_its_size(entry: &Json) -> Vec<Value> {
    let bare = |v: &Json| {
        let own = v.obj().unwrap_or(&[]).iter();
        Json::Obj(own.filter(|(k, _)| k != "solids_mm").cloned().collect())
    };
    let own = entry.obj().unwrap_or(&[]).iter();
    let entry = Json::Obj(
        own.map(|(k, v)| match k.as_str() {
            "geometry" => (k.clone(), bare(v)),
            _ => (k.clone(), v.clone()),
        })
        .collect(),
    );
    let load = sim::ground::scene::solids_for_entry(&entry).ok().flatten();
    defined::solids_of(&entry).into_iter().chain(load).collect()
}

/// `had`, the slots field of a ride of `kind`, with the row of each slot that holds a body as one placed now has it. None
/// where that changes nothing, and for what is no ride.
fn riders_rows(
    kind: &str,
    entry: &Json,
    fields: &BTreeMap<u64, Value>,
    had: Option<&Value>,
) -> Option<Value> {
    entry.get("ride")?;
    let Some(Value::Array(had)) = had else {
        return None;
    };
    let now = import_eden::slot_rows_on_outline(kind, entry, fields)
        .or_else(|| defined::slots_of(entry))?;
    let Value::Array(now) = now else { return None };
    let number = |r: &Value| match r {
        Value::Array(c) => c.first().cloned(),
        _ => None,
    };
    let bodies: BTreeSet<u64> = (1u64..)
        .zip(entry.get("slots")?.obj()?)
        .filter(|(_, (_, s))| s.get("admits").and_then(Json::str) == Some("body"))
        .map(|(n, _)| n)
        .collect();
    let row = |r: &Value| match number(r) {
        Some(Value::Uint(n)) if bodies.contains(&n) => {
            now.iter().find(|w| number(w) == Some(Value::Uint(n)))
        }
        _ => None,
    };
    let rows: Vec<Value> = had.iter().map(|r| row(r).unwrap_or(r).clone()).collect();
    (rows != *had).then_some(Value::Array(rows))
}

/// The eight corners of a box, in the order [`intersects`] takes them.
fn corners(s: &Solid) -> [Vec3; 8] {
    [
        (0, s.y0),
        (1, s.y0),
        (0, s.y1),
        (1, s.y1),
        (3, s.y0),
        (2, s.y0),
        (3, s.y1),
        (2, s.y1),
    ]
    .map(|(k, y): (usize, i64)| Vec3::new(s.ring[k][0], y, s.ring[k][1]))
}

fn meet(a: &[Solid], b: &[Solid]) -> bool {
    a.iter()
        .any(|a| (b.iter()).any(|b| intersects(&corners(a), &corners(b)) != Some(false)))
}

/// Whether a body of `radius` mm with its feet at `p` is in one of `boxes`.
fn body_in(boxes: &[Solid], p: Vec3, radius: i64) -> bool {
    let room = Room::from(radius);
    boxes.iter().any(|s| {
        room.at_height(p.y, [s.y0, s.y1]) && within(&s.ring, [p.x, p.z], room.radius * 1000)
    })
}

/// Whether `real` comes nearer to a body with its feet at `p` than `was`, so that one of some size would be in it that was
/// not, or has its middle in it. No record of what a body wears is read here, so every size is asked.
fn nearer(real: &[Solid], was: &[Solid], p: Vec3) -> bool {
    let into = |s: &Size| body_in(real, p, s.radius_mm()) && !body_in(was, p, s.radius_mm());
    body_in(real, p, 0) || Size::ALL.iter().any(into)
}

fn extent(boxes: &[Solid], points: &[Vec3]) -> Extent {
    let corners = boxes.iter().flat_map(|b| b.ring);
    let all = corners.chain(points.iter().map(|p| [p.x, p.z]));
    all.fold([i64::MAX, i64::MIN, i64::MAX, i64::MIN], |e, [x, z]| {
        [e[0].min(x), e[1].max(x), e[2].min(z), e[3].max(z)]
    })
}

fn near(a: Extent, b: Extent) -> bool {
    let apart =
        |k: usize| a[k].saturating_sub(b[k + 1]) > NEAR || b[k].saturating_sub(a[k + 1]) > NEAR;
    !apart(0) && !apart(2)
}

/// Whether `p` is in one of `boxes`, or on its underside.
fn point_in(boxes: &[Solid], p: Vec3) -> bool {
    let inside = |s: &Solid| (s.y0..s.y1).contains(&p.y) && within(&s.ring, [p.x, p.z], 0);
    boxes.iter().any(inside)
}

/// Whether what has its foot at `p` stands on top of one of `boxes`.
fn on_top(boxes: &[Solid], p: Vec3) -> bool {
    let on = |s: &Solid| (p.y - s.y1).abs() <= ON_TOP && within(&s.ring, [p.x, p.z], 0);
    boxes.iter().any(on)
}

/// Whether what stands on top of one of `was` at `p` has a top of `real` under it at that very height.
fn still_on(real: &[Solid], was: &[Solid], p: Vec3) -> bool {
    let top = |boxes: &[Solid]| {
        let there = boxes.iter().filter(|s| within(&s.ring, [p.x, p.z], 0));
        let near = there.filter(|s| (p.y - s.y1).abs() <= ON_TOP);
        near.map(|s| s.y1).max()
    };
    top(real) == top(was)
}

/// Its boxes at `at`, `rows` in place of those it has.
fn placed(rows: &Value, at: &Xform) -> Option<Vec<Solid>> {
    let fields = BTreeMap::from([(F_SOLIDS, rows.clone())]);
    boxes_of(&fields, at.pos, at.rot).ok()
}

impl Engine {
    /// `id`, a thing of `kind` and `entry` with `fields`, where it was put down and has the box of its size though its
    /// entry lists real boxes, or where it is low and has the one of its highest part (#11397). `rows`: its slots field as
    /// this start leaves it.
    pub(super) fn outdated(
        &self,
        (id, kind): (Id, &str),
        entry: &Json,
        fields: &BTreeMap<u64, Value>,
        rows: Option<&Value>,
    ) -> Option<Outdated> {
        let listed = entry.get("geometry")?.get("solids_mm").is_some();
        let had = fields.get(&F_SOLIDS)?;
        // What of it stands says its state (#11564), whatever size that is.
        if self.laid.seeded.contains(&id)
            || entry.get("roams").is_some()
            || replica::kinds::follows::any(entry)
            || import_eden::entry_name(kind, fields) != plain(kind)
            || crate::buildsafe::rests_unboxed(
                entry,
                fields,
                &self.resting.structure(&self.entries),
            )
        {
            return None;
        }
        let (boxes, as_it_was) = match listed {
            true => (
                sim::ground::scene::solids_for_entry(entry).ok()??,
                of_its_size(entry).contains(had),
            ),
            false => (
                defined::solids_of(entry)?,
                defined::low_box_at_its_highest(entry).as_ref() == Some(had),
            ),
        };
        (boxes != *had && as_it_was).then(|| Outdated {
            id,
            open: defined::under_open(entry) && !fields.contains_key(&F_UNDER_OPEN),
            rows: riders_rows(kind, entry, fields, rows),
            boxes,
        })
    }

    /// The changes that give each of `old` what its entry says, but for those that keep what they have, and why.
    pub(super) fn real_boxes(
        &self,
        tree: &Tree,
        old: Vec<Outdated>,
        now: Micros,
    ) -> R<(Vec<Effect>, Kept)> {
        let mut grounds: BTreeMap<Id, Vec<Stands>> = BTreeMap::new();
        let mut asked: Vec<Asked> = Vec::new();
        for of in old {
            // One that is on no ground, or is carried, waits for a start at which it stands.
            let Some((ground, real, was)) = self.where_it_stands(tree, &of) else {
                continue;
            };
            grounds
                .entry(ground)
                .or_insert_with(|| self.stands_on(tree, ground));
            let extent = extent(&[real.clone(), was.clone()].concat(), &[]);
            asked.push(Asked {
                of,
                ground,
                was,
                real,
                extent,
            });
        }
        // Each is judged beside what the others become. One that keeps its box may be in the way of another that did not
        // meet it before, so they are judged again until none is left out.
        let mut kept = Kept::new();
        loop {
            let all: BTreeMap<Id, &[Solid]> =
                asked.iter().map(|a| (a.of.id, &a.real[..])).collect();
            let why: BTreeMap<Id, &'static str> = asked
                .iter()
                .filter_map(|a| {
                    let around = grounds.get(&a.ground)?;
                    Some((a.of.id, self.in_the_way(tree, a, around, &all)?))
                })
                .collect();
            if why.is_empty() {
                break;
            }
            asked.retain(|a| !why.contains_key(&a.of.id));
            kept.extend(why);
        }
        kept.sort_unstable();
        let effects = asked
            .into_iter()
            .map(|Asked { of, .. }| {
                let set = |(field, to)| replica::effects::Change::Set {
                    node: of.id,
                    field,
                    to,
                    by: None,
                };
                let open = of.open.then_some((F_UNDER_OPEN, Value::Uint(1)));
                let rows = of.rows.map(|r| (F_SLOTS, r));
                let fields = [(F_SOLIDS, of.boxes)].into_iter().chain(rows).chain(open);
                let sets = fields.map(set).collect();
                crate::carrier::entry(tree, of.id, sets, now, Cause::World, Actor::World)
            })
            .collect::<R<Vec<_>>>()?;
        Ok((effects, kept))
    }

    /// The ground `o` stands on, and there the boxes its entry lists and the one it has.
    fn where_it_stands(&self, tree: &Tree, o: &Outdated) -> Option<(Id, Vec<Solid>, Vec<Solid>)> {
        let own = tree.handle(o.id)?;
        let mut h = own;
        while plain(tree.node(h)?.kind().as_str()) != GROUND {
            if carried(tree, h) {
                return None;
            }
            h = tree.handle(tree.node(h)?.parent()?)?;
        }
        let at = xform_to(tree, own, h).ok()?;
        let had = tree.node(own)?.fields().get(&F_SOLIDS)?;
        Some((
            tree.node(h)?.id(),
            placed(&o.boxes, &at)?,
            placed(had, &at)?,
        ))
    }

    /// All that stands on `ground`, but for what is carried and what that holds.
    fn stands_on(&self, tree: &Tree, ground: Id) -> Vec<Stands> {
        let Some(g) = tree.handle(ground) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let below = |h: Handle| tree.children(h).unwrap_or(&[]).iter().copied();
        let mut stack: Vec<(Handle, Vec<Id>)> = below(g).map(|h| (h, Vec::new())).collect();
        while let Some((h, holders)) = stack.pop() {
            let Some(n) = tree.node(h) else { continue };
            let mut held_by = vec![n.id()];
            if n.slot().is_some() {
                held_by.extend(holders);
            }
            let kind = n.kind().as_str();
            let body = self.a_body(kind);
            // Somebody in a place its thing lists no point for is judged by that place.
            if carried(tree, h) && !body {
                continue;
            }
            stack.extend(below(h).map(|c| (c, held_by.clone())));
            // What is on a floor stands there, the floor itself does not.
            if [GROUND, FLOOR, ROOM, WINDOW, PLACE].contains(&plain(kind)) {
                continue;
            }
            // A path or an area at the root of the open ground carries its shape in the world's frame.
            let f = n.fields();
            let shaped = f.contains_key(&F_OUTLINE) || f.contains_key(&F_LINE);
            let at = match shaped && n.parent() == Some(ground) {
                true => Ok(Xform::IDENTITY),
                false => xform_to(tree, h, g),
            };
            let Ok(at) = at else { continue };
            let over = match n.place().map(|p| p.support) {
                Some(Support::Surface { height, .. }) if body => height,
                _ => 0,
            };
            let foot = (!shaped).then(|| Vec3::new(at.pos.x, at.pos.y - over, at.pos.z));
            let places = match body {
                true => Vec::new(),
                false => self.places_in(tree, n.id(), &at),
            };
            let boxes = f.get(&F_SOLIDS).filter(|_| !body);
            let boxes = boxes.and_then(|b| placed(b, &at)).unwrap_or_default();
            let points: Vec<Vec3> = places.iter().copied().chain(foot).collect();
            out.push(Stands {
                id: n.id(),
                extent: extent(&boxes, &points),
                foot,
                boxes,
                places,
                held_by,
                body,
                leaf: f.contains_key(&F_OPEN_DOOR_LINK),
            });
        }
        out
    }

    fn a_body(&self, kind: &str) -> bool {
        (self.rules.kinds.get(kind)).is_some_and(|k| k.owner == "family")
    }

    /// Where somebody sits or lies in `thing`, which stands at `at`.
    fn places_in(&self, tree: &Tree, thing: Id, at: &Xform) -> Vec<Vec3> {
        let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
            return Vec::new();
        };
        let entry =
            crate::edit_places::entry_of(tree, &self.entries, n.kind().as_str(), n.fields());
        let slots = entry.as_deref().and_then(|e| e.get("slots")?.obj());
        let body = |s: &Json| s.get("admits").and_then(Json::str) == Some("body");
        if !slots.unwrap_or(&[]).iter().any(|(_, s)| body(s)) {
            return Vec::new();
        }
        let places = crate::edit_places::entry_and_slots(tree, &self.entries, thing);
        let places = places.map(|(_, s)| s).unwrap_or_default();
        let each = places.iter().flat_map(|b| {
            let more = b.more.iter().filter_map(move |m| b.at.plus(*m).ok());
            [b.at].into_iter().chain(more)
        });
        each.filter_map(|p| at.point(p).ok()).collect()
    }

    /// Why `a` keeps what it has, if it does: `around` is all that stands on its ground, and `all` the real boxes of each
    /// that gets them too.
    fn in_the_way(
        &self,
        tree: &Tree,
        a: &Asked,
        around: &[Stands],
        all: &BTreeMap<Id, &[Solid]>,
    ) -> Option<&'static str> {
        let (id, real, was) = (a.of.id, &a.real[..], &a.was[..]);
        if a.of.rows.is_some() {
            let held = tree.handle(id).and_then(|h| tree.children(h));
            let mut held = held.unwrap_or(&[]).iter().filter_map(|c| tree.node(*c));
            if held.any(|c| self.a_body(c.kind().as_str())) {
                return Some("a Soul is in one of its places");
            }
        }
        let others = around.iter().filter(|s| !s.held_by.contains(&id));
        for s in others {
            let theirs = all.get(&s.id).copied();
            if theirs.is_none() && !near(a.extent, s.extent) {
                continue;
            }
            if (s.foot).is_some_and(|p| on_top(was, p) && !still_on(real, was, p)) {
                return Some("something stands on top of its old box");
            }
            if s.body {
                if (s.foot).is_some_and(|p| nearer(real, was, p)) {
                    return Some("a Soul stands where one of its boxes would be");
                }
                continue;
            }
            if s.places.iter().any(|p| nearer(real, was, *p)) {
                return Some("a place where somebody sits or lies would be in one of its boxes");
            }
            if s.leaf {
                continue;
            }
            let theirs = theirs.unwrap_or(&s.boxes);
            let newly = match theirs.is_empty() {
                true => (s.foot).is_some_and(|p| point_in(real, p) && !point_in(was, p)),
                false => meet(real, theirs) && !meet(was, theirs),
            };
            if newly {
                return Some("another thing stands where one of its boxes would be");
            }
        }
        None
    }
}

/// What a start says of the `given` things that got real boxes and of those that keep what they have. Nothing when there
/// are none.
pub(super) fn said(given: usize, kept: &[(Id, &'static str)]) -> Option<String> {
    if given == 0 && kept.is_empty() {
        return None;
    }
    let mut out = format!(
        "worldd: {given} things that were put down before their kinds had their boxes of today have them now"
    );
    if !kept.is_empty() {
        let named = kept.iter().take(NAMED);
        let named: Vec<String> = named
            .map(|(id, why)| format!("{}: {why}", show(*id)))
            .collect();
        out += &format!(
            "; {} keep the box they had [{}",
            kept.len(),
            named.join("; ")
        );
        out += match kept.len() > NAMED {
            true => "; and more]",
            false => "]",
        };
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_says_how_many_got_their_boxes_and_names_those_that_did_not() {
        assert_eq!(said(0, &[]), None);
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let two = said(2, &[]).unwrap();
        assert!(two.contains(" 2 things") && !two.contains("keep"), "{two}");
        let kept: Vec<_> = (1..=7).map(|n| (id(n), "in the way")).collect();
        let all = said(0, &kept).unwrap();
        assert!(
            all.contains("7 keep") && all.ends_with("; and more]"),
            "{all}"
        );
        assert_eq!(all.matches("in the way").count(), NAMED);
    }

    /// What a kind's things were given before its entry listed boxes: one box of its size.
    #[test]
    fn the_box_of_a_kinds_size_is_that_of_its_entry_without_boxes() {
        let entry = |solids: &str| {
            let text = format!(
                r#"{{"format":"souls-entry/1","kind":"test:wheel","owner":"thing","geometry":{{"bounds_mm":[30000,30000,8000]{solids}}}}}"#
            );
            replica::rules::json::parse(&text).unwrap()
        };
        let listed = of_its_size(&entry(r#","solids_mm":[[0,0,100,100,0,0,900]]"#));
        let row = [0, 0, 15_000, 4_000, 0, 0, 30_000].map(Value::Uint);
        let one = Value::Array(vec![Value::Array(row.to_vec())]);
        assert!(listed.contains(&one), "{listed:?}");
        assert_eq!(listed, of_its_size(&entry("")));
    }
}
