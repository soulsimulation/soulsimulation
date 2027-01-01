//! District plans and build claims (0.131 parity, #3701): a creator's agents share one world without stepping on
//! each other's work, as today's `build district` and `build claim` do.
//!
//! Both are world data, two fields of the zone's root, set by the creator's own edits, so they are in the world's
//! history and an undo or a rewind takes them back with everything else. All numbers are whole millimetres on the
//! root's ground (x, z) and millidegrees.
//!
//! - **District plans** ([`F_DISTRICTS`]): `[[id, title, plots, roads, chapters], ...]`; a plot is
//!   `[id, x, z, width, depth, yaw]` with an optional use name, a road `[id, width, x, z, x, z, ...]`, a chapter a
//!   list of plot ids. A road's points may also be one list, `[id, width, [x, z, ...]]`, the only form before #12248;
//!   no intent carries that one, it is nine levels deep there. Ids, titles and uses are names as every text in an
//!   effect is (`namespace:name`, lowercase: `d:market`, `title:market-quarter`, `p:a`, `use:bakery`, `road:main`);
//!   the creator's command adds the prefixes. At most [`DISTRICTS_MOST`] plans, [`PLOTS_MOST`] plots and
//!   [`ROADS_MOST`] roads a plan, [`ROAD_POINTS_MOST`] points a road (today's limits). A malformed plan is refused
//!   `edit.district-malformed`.
//! - **Zones** ([`F_ZONES`], #3700): today's land-use areas, `[[zone:<name>, use:<use>, [x, z, ...]], ...]`, else
//!   `edit.zone-malformed`.
//! - **Claims** ([`F_CLAIMS`]): `[[id, part, x0, z0, x1, z1], ...]` (`c:house`, `part:roof`), at most [`CLAIMS_MOST`], none overlapping,
//!   else `edit.claim-malformed`. Releasing a claim is setting the field without it.
//!
//! The claim check, in [`super::check`] before the safety rule: an edit sent under a claim (its parameter 6) touches
//! only things inside that claim's area, before and after each operation, and never the root's fields
//! (`edit.outside-claim`); an edit sent under no claim does not touch anything inside a live claim (`edit.claimed`);
//! an edit naming a claim that is not live is refused `edit.claim-unknown`. Where a thing is: the points of its
//! outline (field 11) and line (16) when it has a shape, a road or a lawn standing at its parent's origin (#3962),
//! else its origin, in the root's frame; a removal tests the thing, and a helper's the whole subtree; a move tests each
//! node before and after; a place its spot in its parent (a slot's offset aside); a set of an outline or line the old
//! and the new shape; a removal also the owning end of the doorway its field 7 names, whose rows the unlink rewrites.
//!
//! A helper's edit (#3727) keeps what it builds inside the area too, up to [`EDGE_MM`] past its edge (half a wall drawn
//! along it): the boxes, floors, stairs, doorways, outline and line, as wide as it is, of each thing it places, moves
//! or reshapes, in the frame the ground is read in ([`Left`]). It is judged once, as the whole edit leaves things. What
//! stood just there before the edit is let be, so a thing that reaches over from before may be painted, moved back
//! inside or removed. A thing that goes on a course is judged all the way, with what is on it ([`Left::under_way`]);
//! what the world writes of one under way (who drives it, where its seats run, the stops it makes) is not a helper's to
//! write. A door it places or changes is of a doorway inside the area. Of the open ground a helper changes the land
//! alone, cell by cell inside its area ([`on_the_ground`]), and only where the area holds the ground's own origin,
//! where any edit of the ground is asked. It puts nothing into a thing that is not all inside its area
//! ([`Left::in_another`]). The world's creator is not bound by this, under a claim or none; and it can always take a
//! thing away with all that is in it: under no claim one that is in none itself, else under the claim that it stands in
//! or reaches into. Only a door of a doorway that another claim holds waits for that one.

use super::{Edit, Op, Ref, Refused, reach, refuse};
use crate::apply::Replica;
use crate::encode::{Name, Value};
use crate::ids::{Id, Scope};
use crate::kinds::solid;
use crate::kinds::ways::FLOOR;
use crate::pose::{Quat, Vec3};
use crate::schedule::calls::F_CALLS;
use crate::schedule::course::Course;
use crate::schedule::{F_COURSE, F_SEAT_COURSES, F_STEER};
use crate::select::{F_LINE, F_OUTLINE, F_SLOTS, F_SOLIDS, F_SURFACES};
use crate::tree::Tree;
use crate::world_model::{End, plain};
use std::collections::{BTreeMap, BTreeSet};

/// The root's field holding the district plans.
pub const F_DISTRICTS: u64 = 140;
/// The root's field holding the live claims.
pub const F_CLAIMS: u64 = 141;
pub const CLAIMS_MOST: usize = 8;
pub const DISTRICTS_MOST: usize = 32;
pub const PLOTS_MOST: usize = 48;
pub const ROADS_MOST: usize = 32;
pub const ROAD_POINTS_MOST: usize = 32;
/// The farthest a coordinate may be from the root's origin, mm (1000 km).
const FAR: i64 = 1_000_000_000;
/// A door leaf's field naming its doorway link, and that link's type (`sim::ground::scene`).
const DOOR_LINK: u64 = 7;
const DOORWAY: &str = "eden:doorway";
/// A room, whose doorways' rows are in the frame of the thing its floor is in (`sim::ground::scene`).
const ROOM: &str = "eden:room";
/// The other fields that say where a thing is (`sim::ground::scene`, `sim::links`): how wide its line is, whether
/// it is water, its stairs and its doorways; and the open ground's tile size and tiles.
const F_LINE_WIDTH: u64 = 17;
const F_PLACE_OF: u64 = 20;
const WATER: &str = "eden:water";
const F_STAIRS: u64 = 21;
const F_DOORWAYS: u64 = 22;
const F_TILE_SIZE: u64 = 24;
const F_TILES: u64 = 25;

/// A live claim: its id, the part of the work it is for, its area `[x0, z0, x1, z1]` in mm, x0 < x1, z0 < z1, and the
/// helper that builds under it (#3727): a creator-scope actor of its own, which may edit only under this claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub id: Name,
    pub part: Name,
    pub area: [i64; 4],
    pub helper: Option<Id>,
}

impl Claim {
    /// Whether a point (µm, the root's frame) is inside, its far edges outside.
    fn holds(&self, p: Vec3) -> bool {
        let [x0, z0, x1, z1] = self.area.map(|v| v * 1000);
        (x0..x1).contains(&p.x) && (z0..z1).contains(&p.z)
    }

    /// How far a point (µm, the root's frame) lies past the area's edge, in mm, a part of one counted whole; 0 for one
    /// inside or on the edge.
    fn past(&self, [x, z]: [i64; 2]) -> i64 {
        let [x0, z0, x1, z1] = self.area.map(|v| v * 1000);
        let over = [(x0, x), (x, x1), (z0, z), (z, z1)].map(|(a, b)| a.saturating_sub(b));
        over.into_iter().fold(0, i64::max).saturating_add(999) / 1000
    }

    fn show(&self) -> String {
        let [x0, z0, x1, z1] = self.area;
        format!(
            "claim {} ({}) over x {x0}..{x1}, z {z0}..{z1} mm",
            self.id.as_str(),
            self.part.as_str()
        )
    }
}

fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

fn near(v: &Value) -> Result<i64, String> {
    int(v)
        .filter(|n| n.unsigned_abs() <= FAR.unsigned_abs())
        .ok_or_else(|| format!("{v:?} is not a whole number of mm within {FAR}"))
}

/// Whole millimetres within [`FAR`], in µm.
fn um(v: &Value) -> Option<i64> {
    Some(near(v).ok()? * 1000)
}

fn name(v: &Value, what: &str) -> Result<Name, String> {
    match v {
        Value::Text(n) if !n.as_str().is_empty() && n.as_str().len() <= 64 => Ok(n.clone()),
        _ => Err(format!("{what} is a name")),
    }
}

fn list<'a>(v: &'a Value, what: &str, most: usize) -> Result<&'a [Value], String> {
    match v {
        Value::Array(a) if a.len() <= most => Ok(a),
        Value::Array(a) => Err(format!("{} {what}, over {most}", a.len())),
        _ => Err(format!("{what} are a list")),
    }
}

/// Every text in `v` is a name an effect may carry (`namespace:name`), else what is not.
fn names_only(v: &Value) -> Result<(), String> {
    crate::effects::not_a_name(v).map_or(Ok(()), |t| {
        Err(format!(
            "{t:?} is not a name like c:house (lowercase namespace:name)"
        ))
    })
}

/// A claim's helper as its row holds it: the name `helper:h<32 hex scope>-<counter>` (a name's part starts with a
/// letter), the creator-scope actor the gateway minted for it (#3727). An id's own form is read too.
fn helper_of(v: &Value) -> Result<Id, String> {
    let bad = || "a claim's helper is helper:h<32 hex>-<counter>".to_owned();
    match v {
        Value::Text(t) => {
            let (scope, n) = t
                .as_str()
                .strip_prefix("helper:h")
                .and_then(|r| r.split_once('-'))
                .ok_or_else(bad)?;
            let scope: [u8; 16] = crate::encode::from_hex(scope)
                .ok()
                .and_then(|b| b.try_into().ok())
                .ok_or_else(bad)?;
            Id::new(crate::ids::Scope(scope), n.parse().map_err(|_| bad())?).ok_or_else(bad)
        }
        _ => crate::effects::read_id(v).map_err(|_| bad()),
    }
}

/// The claims a field value holds, checked: names, areas, the limit, no id twice, no overlap.
pub fn read_claims(v: &Value) -> Result<Vec<Claim>, String> {
    names_only(v)?;
    let mut out: Vec<Claim> = Vec::new();
    for row in list(v, "claims", CLAIMS_MOST)? {
        let Value::Array(r) = row else {
            return Err("a claim is [id, part, x0, z0, x1, z1]".into());
        };
        let ([id, part, x0, z0, x1, z1], helper) = (r.get(..6).unwrap_or(&[]), r.get(6)) else {
            return Err("a claim is [id, part, x0, z0, x1, z1, helper?]".into());
        };
        if r.len() > 7 {
            return Err("a claim is [id, part, x0, z0, x1, z1, helper?]".into());
        }
        let c = Claim {
            id: name(id, "a claim's id")?,
            part: name(part, "a claim's part")?,
            area: [near(x0)?, near(z0)?, near(x1)?, near(z1)?],
            helper: helper.map(helper_of).transpose()?,
        };
        let [x0, z0, x1, z1] = c.area;
        if x0 >= x1 || z0 >= z1 {
            return Err(format!("{}: x0 < x1 and z0 < z1", c.show()));
        }
        if let Some(o) = out.iter().find(|o| o.id == c.id) {
            return Err(format!("claim id {} is used twice", o.id.as_str()));
        }
        if let Some(o) = out
            .iter()
            .find(|o| c.helper.is_some() && o.helper == c.helper)
        {
            return Err(format!("{} has the helper of {}", c.show(), o.show()));
        }
        if let Some(o) = out.iter().find(|o| {
            let [a0, b0, a1, b1] = o.area;
            x0 < a1 && a0 < x1 && z0 < b1 && b0 < z1
        }) {
            return Err(format!("{} overlaps {}", c.show(), o.show()));
        }
        out.push(c);
    }
    Ok(out)
}

/// Checks a field value as district plans (see the module's notes).
pub fn read_districts(v: &Value) -> Result<(), String> {
    names_only(v)?;
    let mut ids = BTreeSet::new();
    for d in list(v, "district plans", DISTRICTS_MOST)? {
        let Value::Array(d) = d else {
            return Err("a plan is [id, title, plots, roads, chapters]".into());
        };
        let [id, title, plots, roads, chapters] = d.as_slice() else {
            return Err("a plan is [id, title, plots, roads, chapters]".into());
        };
        let id = name(id, "a plan's id")?;
        name(title, "a plan's title")?;
        if !ids.insert(id.clone()) {
            return Err(format!("plan {} is recorded twice", id.as_str()));
        }
        let mut plot_ids = BTreeSet::new();
        let plots = list(plots, "plots", PLOTS_MOST)?;
        if plots.is_empty() {
            return Err(format!("plan {} has no plots", id.as_str()));
        }
        for p in plots {
            let Value::Array(p) = p else {
                return Err("a plot is [id, x, z, width, depth, yaw, use?]".into());
            };
            let (head, rest) = p.split_at(p.len().min(6));
            let [pid, x, z, w, dep, yaw] = head else {
                return Err("a plot is [id, x, z, width, depth, yaw, use?]".into());
            };
            let pid = name(pid, "a plot's id")?;
            for v in [x, z, yaw] {
                near(v)?;
            }
            if [w, dep]
                .iter()
                .any(|v| near(v).is_ok_and(|n| n <= 0) || near(v).is_err())
            {
                return Err(format!(
                    "plot {}: width and depth are positive mm",
                    pid.as_str()
                ));
            }
            match rest {
                [] => {}
                [u] => {
                    name(u, "a plot's use")?;
                }
                _ => return Err("a plot is [id, x, z, width, depth, yaw, use?]".into()),
            }
            if !plot_ids.insert(pid.clone()) {
                return Err(format!(
                    "plot {} is in plan {} twice",
                    pid.as_str(),
                    id.as_str()
                ));
            }
        }
        for r in list(roads, "roads", ROADS_MOST)? {
            let Value::Array(r) = r else {
                return Err("a road is [id, width, x, z, x, z, ...]".into());
            };
            let [rid, w, path @ ..] = r.as_slice() else {
                return Err("a road is [id, width, x, z, x, z, ...]".into());
            };
            name(rid, "a road's id")?;
            if near(w).map_or(true, |n| n <= 0) {
                return Err("a road's width is positive mm".into());
            }
            let pts: &[Value] = match path {
                [Value::Array(before)] => before,
                own => own,
            };
            if pts.len() > ROAD_POINTS_MOST * 2 {
                return Err(format!(
                    "{} road coordinates, over {}",
                    pts.len(),
                    ROAD_POINTS_MOST * 2
                ));
            }
            if pts.len() < 4 || !pts.len().is_multiple_of(2) {
                return Err("a road's path is at least two x, z points".into());
            }
            for v in pts {
                near(v)?;
            }
        }
        let mut chaptered = BTreeSet::new();
        for c in list(chapters, "chapters", PLOTS_MOST)? {
            for p in list(c, "a chapter's plots", 8)? {
                let p = name(p, "a chapter's plot")?;
                if !plot_ids.contains(&p) || !chaptered.insert(p.clone()) {
                    return Err(format!(
                        "chapter plot {} is unknown or in two chapters",
                        p.as_str()
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The root's field holding the land-use zones (#3700): `[[name, use, [x, z, x, z, ...]], ...]`, a name `zone:<x>`,
/// a use one of [`USES`] as `use:<use>`, an outline of 3 to [`ZONE_POINTS_MOST`] points in mm, at most [`ZONES_MOST`].
pub const F_ZONES: u64 = 142;
pub const ZONES_MOST: usize = 64;
pub const ZONE_POINTS_MOST: usize = 64;
/// Today's land uses.
pub const USES: [&str; 7] = [
    "residential",
    "commercial",
    "park",
    "farm",
    "civic",
    "industrial",
    "wild",
];

/// Checks a field value as zones.
pub fn read_zones(v: &Value) -> Result<(), String> {
    names_only(v)?;
    let mut seen = BTreeSet::new();
    for z in list(v, "zones", ZONES_MOST)? {
        let Value::Array(z) = z else {
            return Err("a zone is [name, use, [x, z, ...]]".into());
        };
        let [n, u, outline] = z.as_slice() else {
            return Err("a zone is [name, use, [x, z, ...]]".into());
        };
        let n = name(n, "a zone's name")?;
        if !n.as_str().starts_with("zone:") || !seen.insert(n.clone()) {
            return Err(format!(
                "{} is not zone:<name>, or is named twice",
                n.as_str()
            ));
        }
        let u = name(u, "a zone's use")?;
        if !u
            .as_str()
            .strip_prefix("use:")
            .is_some_and(|x| USES.contains(&x))
        {
            return Err(format!(
                "{} is not one of use:{}",
                u.as_str(),
                USES.join("|use:")
            ));
        }
        let pts = list(outline, "outline coordinates", ZONE_POINTS_MOST * 2)?;
        if pts.len() < 6 || pts.len() % 2 != 0 {
            return Err(format!(
                "zone {}: an outline is at least three x, z points",
                n.as_str()
            ));
        }
        for p in pts {
            near(p)?;
        }
    }
    Ok(())
}

/// The world's own words for its kinds, on its root (#6449). A creator's client writes and reads them; the engine reads
/// none.
pub const F_KIND_WORDS: u64 = 110;

/// The numbers a thing is drawn by, JSON text as bytes (`import_eden::F_PARAMS`): `{}` says none.
pub const F_PARAMS: u64 = 19;

/// The value a field of this module reads as unset (an empty list; 0 for an owner or access mark; no rows for a tint;
/// nothing of how weathered a thing is, #11553; 0 for the kind a thing is shown as and `{}` for the numbers it is drawn by, #11801; no place for the world's
/// arrival, #5006; no palette for the open ground, #8148, and no colours of its own, #11569; no rows for the definitions of its own that it keeps, 102, #10541, and no
/// openings for a hedge, 172, #11141; and 0 for a title, other names, a
/// description or uses, as `about --clear` writes, and for the world's words for its kinds, as `kind-words --clear` does,
/// #9804; and 0 for a thing's or a place's hours, since an empty list is a place always closed, and for a named place's
/// building, 107, as the creator's client writes for a place that leaves its building, #9876; the whole of its kind's
/// size for a thing's size), so an undo can take back a batch that added the field: T6 has no unset, and a set to this
/// value reads the same as none.
pub fn neutral(field: u64) -> Option<Value> {
    match field {
        crate::ground_palette::F_GROUND_PALETTE => Some(crate::ground_palette::unset()),
        crate::mood::F_GROUND_COLOURS => Some(Value::Array(Vec::new())),
        F_DISTRICTS | F_CLAIMS | F_ZONES | 102 | 172 => Some(Value::Array(Vec::new())),
        crate::tint::F_TINT
        | crate::weathered::F_WORN
        | crate::road::F_ROAD
        | crate::arrival::F_ARRIVAL => Some(Value::Array(Vec::new())),
        crate::who_may::F_OWNER | crate::who_may::F_ACCESS | F_KIND_WORDS => Some(Value::Uint(0)),
        crate::schedule::F_HOURS | crate::kinds::defined::F_SHOWN_AS | 107 => Some(Value::Uint(0)),
        // A thing of no size of its own is as large as its kind.
        crate::tree::F_SCALE => Some(Value::Uint(1_000_000)),
        F_PARAMS => Some(Value::Bytes(b"{}".to_vec())),
        // Not a labelled part's box (108): it is set as the label is placed.
        n if n != 108 && crate::fields::WORDS.contains(&n) => Some(Value::Uint(0)),
        _ => None,
    }
}

/// Whether `actor` may edit at all: the world's creator, or a live claim's helper sending under that very claim
/// (#3727). The claim check ([`judge`]) then keeps the helper inside it.
pub fn admits(edit: &Edit, copy: &Replica, creator: Id) -> bool {
    match edit.actor {
        crate::effects::Actor::Creator(a) if a == creator => true,
        crate::effects::Actor::Creator(a) => edit
            .claim
            .as_ref()
            .is_some_and(|c| live(copy).iter().any(|x| &x.id == c && x.helper == Some(a))),
        _ => false,
    }
}

/// A node's slot, place and turn as a move would set them (see [`crate::select::to_root_point_moved`]).
type Moved = (Id, Option<u64>, Vec3, Quat);

/// Where a thing is in its own frame, µm: the points of its outline and line when it has a shape (a road, a lawn,
/// which stand at their parent's origin, #3962), read as `select` reads a shape; else its origin. `None` for a shape
/// that does not read.
fn locals(fields: &BTreeMap<u64, Value>) -> Vec<Option<Vec3>> {
    match crate::select::shape_points(fields) {
        Some(p) if p.is_empty() => vec![Some(Vec3::ZERO)],
        Some(p) => p.into_iter().map(Some).collect(),
        None => vec![None],
    }
}

/// Whether a set of `field` reshapes a thing.
fn reshapes(field: u64) -> bool {
    field == crate::select::F_OUTLINE || field == crate::select::F_LINE
}

/// A node's own fields on the copy (none for a node it does not hold), read where they are: a large ground's are the
/// whole world's tiles, and this runs at the tick too.
fn fields_of(tree: &Tree, id: Id) -> &BTreeMap<u64, Value> {
    static NONE: BTreeMap<u64, Value> = BTreeMap::new();
    tree.handle(id)
        .and_then(|h| tree.node(h))
        .map_or(&NONE, |n| n.fields())
}

/// Where a node on the copy is ([`locals`]) in the root's frame, as `moved` would put it.
fn node_points(
    tree: &Tree,
    id: Id,
    fields: &BTreeMap<u64, Value>,
    moved: Option<Moved>,
) -> Vec<Option<Vec3>> {
    locals(fields)
        .into_iter()
        .map(|q| match moved {
            None => crate::select::to_root_point(tree, id, q?),
            Some(m) => crate::select::to_root_point_moved(tree, id, q?, m),
        })
        .collect()
}

/// Where a thing with `fields` set at `position`, turned `orientation`, would be: `to_root` takes a point in its
/// parent's frame into the root's.
fn set_points(
    fields: &BTreeMap<u64, Value>,
    position: Vec3,
    orientation: Quat,
    to_root: impl Fn(Vec3) -> Option<Vec3>,
) -> Vec<Option<Vec3>> {
    locals(fields)
        .into_iter()
        .map(|q| to_root(position.plus(orientation.rotate(q?).ok()?).ok()?))
        .collect()
}

/// The claim check for an undo or a redo (#3727): the lead's, under no claim, so no change it would write may touch
/// a live claim's area, before or after. Run on the checker's copy and again on the live copy at the tick.
pub fn judge_effects(copy: &Replica, effects: &[crate::effects::Effect]) -> Result<(), Refused> {
    use crate::effects::{Body, Change};
    let claims = live(copy);
    if claims.is_empty() {
        return Ok(());
    }
    let tree = copy.tree();
    let root = tree.node(tree.root()).map(|n| n.id());
    let at = |id: Id| node_points(tree, id, fields_of(tree, id), None);
    let below = |id: Id| {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(x) = stack.pop() {
            out.push(x);
            if let Some(cs) = tree.handle(x).and_then(|h| tree.children(h)) {
                stack.extend(cs.iter().filter_map(|c| tree.node(*c)).map(|n| n.id()));
            }
        }
        out
    };
    let mut points: Vec<Option<Vec3>> = Vec::new();
    for e in effects {
        let Body::Changes(cs) = &e.body else { continue };
        for c in cs {
            match &c.change {
                Change::Create { pose, fields, .. } => {
                    points.extend(set_points(fields, pose.position, pose.orientation, |p| {
                        crate::select::to_root_point(tree, pose.frame.node, p)
                    }))
                }
                Change::Reparent { node, pose, .. } => {
                    let same = tree
                        .handle(*node)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| n.parent())
                        == Some(pose.frame.node);
                    for d in below(*node) {
                        let f = fields_of(tree, d);
                        points.extend(node_points(tree, d, f, None));
                        if same {
                            points.extend(node_points(
                                tree,
                                d,
                                f,
                                Some((*node, pose.frame.slot, pose.position, pose.orientation)),
                            ));
                        } else if d == *node {
                            points.extend(set_points(f, pose.position, pose.orientation, |p| {
                                crate::select::to_root_point(tree, pose.frame.node, p)
                            }));
                        }
                    }
                }
                Change::Set {
                    node, field, to, ..
                } if Some(*node) != root => {
                    let f = fields_of(tree, *node);
                    points.extend(node_points(tree, *node, f, None));
                    if reshapes(*field) {
                        let mut f = f.clone();
                        f.insert(*field, to.clone());
                        points.extend(node_points(tree, *node, &f, None));
                    }
                }
                // #8380: a rows write is judged as a set of its field: at the node, and at its new shape too.
                Change::Rows {
                    node,
                    field,
                    rows,
                    len,
                } if Some(*node) != root => {
                    let f = fields_of(tree, *node);
                    points.extend(node_points(tree, *node, f, None));
                    if reshapes(*field)
                        && let Ok(to) = super::rows_applied(f.get(field), rows, *len)
                    {
                        let mut f = f.clone();
                        f.insert(*field, to);
                        points.extend(node_points(tree, *node, &f, None));
                    }
                }
                Change::Remove { node } => points.extend(below(*node).into_iter().flat_map(at)),
                // A link is judged at both its ends, since the walkers' map changes at each (#3728, #3934 review); an
                // unlink is written with its owning end's rows, a set judged above.
                Change::Link { ends, .. } => points.extend(ends.iter().flat_map(|e| at(*e))),
                _ => {}
            }
        }
    }
    // A point that cannot be read (a node created by the same undo) is judged by where its creation puts it.
    for p in points.into_iter().flatten() {
        if let Some(c) = claims.iter().find(|c| c.holds(p)) {
            return refuse(
                None,
                "edit.claimed",
                format!(
                    "x {} z {} mm is inside {}: release it first",
                    p.x / 1000,
                    p.z / 1000,
                    c.show()
                ),
            );
        }
    }
    Ok(())
}

/// The live claims on a copy: those its root holds.
pub fn live(copy: &Replica) -> Vec<Claim> {
    let tree = copy.tree();
    tree.node(tree.root())
        .and_then(|n| n.fields().get(&F_CLAIMS).cloned())
        .and_then(|v| read_claims(&v).ok())
        .unwrap_or_default()
}

/// What an operation touches: points in the root's frame (µm), and whether it writes the root itself.
#[derive(Default)]
struct Touch {
    points: Vec<Vec3>,
    root: bool,
    lost: bool,
}

/// A node placed earlier in the batch: its parent, its spot there, its fields, and how far moves of a node on the copy
/// above it have carried it (`None` once that cannot be read).
struct Placed {
    kind: Name,
    parent: Ref,
    slot: Option<u64>,
    position: Vec3,
    orientation: Quat,
    fields: BTreeMap<u64, Value>,
    shift: Option<Vec3>,
}

/// A point in `parent`'s frame (µm) in the root's; a node placed in this batch is taken at its origin, unturned.
fn point_in(tree: &Tree, placed: &BTreeMap<u64, Placed>, parent: Ref, p: Vec3) -> Option<Vec3> {
    match parent {
        Ref::Node(id) => crate::select::to_root_point(tree, id, p),
        Ref::New(_) => origin(tree, placed, parent)?.plus(p).ok(),
    }
}

/// Where a node's origin is in the root's frame.
fn origin(tree: &Tree, placed: &BTreeMap<u64, Placed>, r: Ref) -> Option<Vec3> {
    match r {
        Ref::Node(id) => crate::select::to_root_point(tree, id, Vec3::ZERO),
        Ref::New(n) => {
            let x = placed.get(&n)?;
            point_in(tree, placed, x.parent, x.position)?
                .plus(x.shift?)
                .ok()
        }
    }
}

/// Where a node is ([`locals`]) in the root's frame.
fn points_of(tree: &Tree, placed: &BTreeMap<u64, Placed>, r: Ref) -> Vec<Option<Vec3>> {
    match r {
        Ref::Node(id) => node_points(tree, id, fields_of(tree, id), None),
        Ref::New(n) => match placed.get(&n) {
            None => vec![None],
            Some(x) => set_points(&x.fields, x.position, x.orientation, |p| {
                point_in(tree, placed, x.parent, p)?.plus(x.shift?).ok()
            }),
        },
    }
}

/// How far past its area's edge what a helper builds may reach, mm: half a wall drawn along the edge.
pub const EDGE_MM: i64 = 100;

/// A node's slot, place and turn as an edit leaves it.
type Stand = (Option<u64>, Vec3, Quat);

/// A thing's frame in the root's: its origin (µm) and its turn.
type Frame = (Vec3, Quat);

/// A piece of a thing on the ground: what it is, its row, and its corners (x, z, µm) in the root's frame.
type Piece = (&'static str, usize, Vec<[i64; 2]>);

/// How a thing goes on its course ([`F_COURSE`]), in the root's frame, µm: how far it gets from where it was placed, the
/// least along x and z and the most; and, on a course that turns it, the middle it turns about.
#[derive(Clone, Copy)]
struct Going {
    by: [i64; 4],
    about: Option<[i64; 2]>,
}

/// How each thing asked so far goes: `Some(None)` for one with no course, `None` where that cannot be read
/// ([`Left::going`]).
type Goings = BTreeMap<Ref, Option<Option<Going>>>;

/// Where things are as an edit leaves them, for a helper's area.
struct Left<'a> {
    tree: &'a Tree,
    placed: &'a BTreeMap<u64, Placed>,
    /// Where the edit leaves the nodes that it moves.
    moved: &'a BTreeMap<Id, Stand>,
    /// The fields that lay a thing out ([`lays_out`]) as it writes them on nodes of the copy.
    shapes: &'a BTreeMap<(Id, u64), Value>,
}

impl Left<'_> {
    fn field(&self, r: Ref, field: u64) -> Option<&Value> {
        match r {
            Ref::Node(id) => self
                .shapes
                .get(&(id, field))
                .or_else(|| fields_of(self.tree, id).get(&field)),
            Ref::New(n) => self.placed.get(&n)?.fields.get(&field),
        }
    }

    fn kind(&self, r: Ref) -> Option<Name> {
        Some(match r {
            Ref::Node(id) => self.tree.node(self.tree.handle(id)?)?.kind().clone(),
            Ref::New(n) => self.placed.get(&n)?.kind.clone(),
        })
    }

    /// What a node is in, `Some(None)` for the root; `None` for a node that is not there.
    fn parent(&self, r: Ref) -> Option<Option<Ref>> {
        Some(match r {
            Ref::Node(id) => {
                let n = self.tree.node(self.tree.handle(id)?)?;
                n.parent().map(Ref::Node)
            }
            Ref::New(n) => Some(self.placed.get(&n)?.parent),
        })
    }

    fn stand(&self, r: Ref) -> Option<Stand> {
        match r {
            Ref::Node(id) => self.moved.get(&id).copied().or_else(|| {
                let n = self.tree.node(self.tree.handle(id)?)?;
                let at = n.place().map(|p| (p.position, p.orientation));
                let (position, turn) = at.unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                Some((n.slot(), position, turn))
            }),
            Ref::New(n) => {
                let x = self.placed.get(&n)?;
                Some((x.slot, x.position, x.orientation))
            }
        }
    }

    /// The point of slot `n` of `r` in its frame, when its slots' rows give it one.
    fn slot_point(&self, r: Ref, n: u64) -> Option<Vec3> {
        let Some(Value::Array(rows)) = self.field(r, F_SLOTS) else {
            return None;
        };
        rows.iter().find_map(|row| match row {
            Value::Array(row) if row.first().and_then(int) == i64::try_from(n).ok() => {
                let at = |k: usize| um(row.get(k)?);
                Some(Vec3::new(at(1)?, at(2)?, at(3)?))
            }
            _ => None,
        })
    }

    /// A thing's own frame, each thing it is in standing as the edit leaves it, as `sim::ground::scene::xform_to` makes
    /// it: what is in a slot stands from the slot's point, and the slot's own turn does not turn it.
    fn frame(&self, r: Ref) -> Option<Frame> {
        let Some(parent) = self.parent(r)? else {
            return Some((Vec3::ZERO, Quat::IDENTITY));
        };
        let (slot, position, turn) = self.stand(r)?;
        let (at, on) = self.frame(parent)?;
        let point = slot.and_then(|n| self.slot_point(parent, n));
        let p = point.unwrap_or(Vec3::ZERO).plus(position).ok()?;
        Some((at.plus(on.rotate(p).ok()?).ok()?, on.then(turn).ok()?))
    }

    /// Each piece of a thing, in the frame that `sim::ground::scene` reads it in: its place, when it has no outline and
    /// no line; its boxes; its outline and its line, as wide as it is; its floors and stairs; its doorways. `None` when
    /// one of them cannot be read.
    fn pieces(&self, r: Ref) -> Option<Vec<Piece>> {
        let kind = self.kind(r)?;
        let kind = plain(kind.as_str());
        let own = self.frame(r)?;
        let parent = self.parent(r)?;
        // What is drawn on the open ground is in the ground's frame, wherever it stands itself ([`reach`]).
        let drawn = reach::DRAWN.iter().any(|&f| self.field(r, f).is_some());
        let laid = match parent.filter(|&p| drawn && self.is_ground(p)) {
            Some(ground) => self.frame(ground)?,
            None => own,
        };
        let mut out = Vec::new();
        let outline = self
            .field(r, F_OUTLINE)
            .map_or(Some(Vec::new()), |v| ring(v, 0))?;
        let line = self
            .field(r, F_LINE)
            .map_or(Some(Vec::new()), |v| ring(v, 0))?;
        if outline.is_empty() && line.is_empty() {
            out.push(("place", 0, vec![[own.0.x, own.0.z]]));
        }
        if let Some(v) = self.field(r, F_SOLIDS) {
            let rows = BTreeMap::from([(F_SOLIDS, v.clone())]);
            let boxes = solid::now(&rows, laid.0, laid.1).ok()?;
            let boxes = boxes.into_iter().enumerate();
            out.extend(boxes.map(|(k, b)| ("box", k, b.ring.to_vec())));
        }
        out.push(("outline", 0, corners(laid, &outline)?));
        out.push(("line", 0, corners(laid, &line)?));
        if let Some(width) = self.field(r, F_LINE_WIDTH) {
            let place_of = self.field(r, F_PLACE_OF);
            let water = matches!(place_of, Some(Value::Text(t)) if t.as_str() == WATER);
            let width = near(width).ok()?;
            for (k, piece) in wide(laid, &line, width, water)?.into_iter().enumerate() {
                out.push(("line", k, piece));
            }
        }
        // A declared floor's surfaces and stairs are read in the frame of the thing it is of, whatever its own place.
        let mut frames = vec![own];
        if let Some(of) = parent.filter(|_| kind == FLOOR) {
            frames.push(self.frame(of)?);
        }
        for frame in frames {
            for (k, row) in rows(self.field(r, F_SURFACES))?.enumerate() {
                let y = row.first().map_or(Some(0), um)?;
                for v in row {
                    if matches!(v, Value::Array(_)) {
                        out.push(("floor", k, corners(frame, &ring(v, y)?)?));
                    }
                }
            }
            for (k, row) in rows(self.field(r, F_STAIRS))?.enumerate() {
                let (Some(width), Some(line)) = (row.get(3), row.get(6)) else {
                    continue;
                };
                let width = near(width).ok()?;
                // From its foot's height to its top's.
                for y in [4, 5] {
                    let line = ring(line, row.get(y).map_or(Some(0), um)?)?;
                    out.push(("stair", k, corners(frame, &line)?));
                    for piece in wide(frame, &line, width, false)? {
                        out.push(("stair", k, piece));
                    }
                }
            }
        }
        // A room's doorways are in the frame of the thing its floor is of, at the room's height.
        let (frame, y) = match parent.filter(|_| kind == ROOM) {
            Some(floor) => (self.frame(self.parent(floor)??)?, self.stand(r)?.1.y),
            None => (own, 0),
        };
        for (k, row) in rows(self.field(r, F_DOORWAYS))?.enumerate() {
            // A row with no spot is another link's.
            let (Some(x), Some(z)) = (row.get(2), row.get(3)) else {
                continue;
            };
            let at = Vec3::new(um(x)?, y, um(z)?);
            // Its opening, from end to end: half its width each way along its turn.
            let turn = row.get(4).map_or(Some(0), int)?;
            let width = row.get(5).map_or(Some(0), |w| near(w).ok())?;
            let along = Quat::from_yaw_mdeg(turn).ok()?;
            let half = along.rotate(Vec3::new(width.abs() * 500, 0, 0)).ok()?;
            let ends = [at.plus(half).ok()?, at.minus(half).ok()?];
            out.push(("doorway", k, corners(frame, &ends)?));
        }
        Some(out)
    }

    /// How `r` itself goes on its course; `None` when that cannot be read. An empty map is no course: the world writes it
    /// on one it has put down.
    fn going(&self, r: Ref) -> Option<Option<Going>> {
        let course = match self.field(r, F_COURSE) {
            None => return Some(None),
            Some(v) if is_empty(v) => return Some(None),
            Some(v) => Course::read(v)?,
        };
        let (_, stood, _) = self.stand(r)?;
        let (at, turn) = self.frame(r)?;
        let on = match self.parent(r)? {
            Some(parent) => self.frame(parent)?.1,
            None => Quat::IDENTITY,
        };
        let mut by = [0; 4];
        for s in &course.stations {
            let d = on.rotate(s.at.minus(stood).ok()?).ok()?;
            by = [
                by[0].min(d.x),
                by[1].min(d.z),
                by[2].max(d.x),
                by[3].max(d.z),
            ];
        }
        // It turns about the up of what it is in, and stands upright then: read only where both are upright now.
        let turns = !course.going.ways.is_empty();
        let up = Vec3::new(0, 1_000_000, 0);
        if turns && [on, turn].iter().any(|q| q.rotate(up) != Ok(up)) {
            return None;
        }
        let about = turns.then_some([at.x, at.z]);
        Some(Some(Going { by, about }))
    }

    /// `pieces`, those of `r`, and, where it or anything it is in goes on a course, one more: the ground they are over
    /// on the way. Between two stations a thing goes straight, so a box about them at each holds them all the way; where
    /// it turns, a box all round its middle does. `None` when a course cannot be read. `known` keeps what was asked.
    fn under_way(&self, r: Ref, mut pieces: Vec<Piece>, known: &mut Goings) -> Option<Vec<Piece>> {
        let mut over: Option<Vec<[i64; 2]>> = None;
        let mut up = Some(r);
        while let Some(on) = up {
            let going = *known.entry(on).or_insert_with(|| self.going(on));
            if let Some(Going { by, about }) = going? {
                let mut at = over.unwrap_or_else(|| {
                    let corners = pieces.iter().flat_map(|(.., corners)| corners);
                    corners.copied().collect()
                });
                if let Some([x, z]) = about {
                    let far = |p: &[i64; 2]| {
                        let [dx, dz] = [
                            i128::from(p[0]) - i128::from(x),
                            i128::from(p[1]) - i128::from(z),
                        ];
                        dx.checked_mul(dx)?.checked_add(dz.checked_mul(dz)?)
                    };
                    let far = at.iter().map(far).collect::<Option<Vec<_>>>()?;
                    let far = i64::try_from(far.into_iter().max()?.isqrt() + 1).ok()?;
                    at = vec![
                        [x.checked_sub(far)?, z.checked_sub(far)?],
                        [x.checked_add(far)?, z.checked_add(far)?],
                    ];
                }
                let of = |axis: usize| at.iter().map(move |p| p[axis]);
                let [x0, z0] = [
                    of(0).min()?.checked_add(by[0])?,
                    of(1).min()?.checked_add(by[1])?,
                ];
                let [x1, z1] = [
                    of(0).max()?.checked_add(by[2])?,
                    of(1).max()?.checked_add(by[3])?,
                ];
                over = Some(vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]);
            }
            up = self.parent(on)?;
        }
        pieces.extend(over.map(|corners| ("course", 0, corners)));
        Some(pieces)
    }

    /// The middle of the doorway `link`, whose row `owner` has, in the root's frame.
    fn doorway(&self, owner: Ref, link: Id) -> Option<Vec3> {
        let link = Some(link.to_value());
        let mut all = rows(self.field(owner, F_DOORWAYS))?;
        let k = all.position(|row| row.first() == link.as_ref())?;
        let is = |(what, n, _): &Piece| *what == "doorway" && *n == k;
        let (.., ends) = self.pieces(owner)?.into_iter().find(is)?;
        let mid = |axis: usize| Some(ends.first()?[axis] / 2 + ends.last()?[axis] / 2);
        Some(Vec3::new(mid(0)?, 0, mid(1)?))
    }

    /// A field of rows of `r` with the row of a link the edit makes: `link` for the link's id ([`unnamed`]), and `row`.
    fn with_row(&self, r: Ref, field: u64, link: &Value, row: &[Value]) -> Value {
        let mut rows = match self.field(r, field) {
            Some(Value::Array(rows)) => rows.clone(),
            _ => Vec::new(),
        };
        let link = std::iter::once(link.clone());
        rows.push(Value::Array(link.chain(row.iter().cloned()).collect()));
        Value::Array(rows)
    }

    /// The first thing of the world's that `r`, one this edit places, is in and that `c` does not hold all of, up to
    /// [`EDGE_MM`] past its edge: another's house, whose inside is not a helper's to furnish. The open ground and the
    /// world itself are everybody's to build on, and in a world with no open ground what stands right in the world: its
    /// rooms are its floor. `known` keeps the answer for each thing asked before.
    fn in_another(&self, c: &Claim, r: Ref, known: &mut BTreeMap<Ref, bool>) -> Option<Ref> {
        let mut at = r;
        while let Some(up) = self.parent(at)? {
            let above = self.parent(up)??;
            if self.is_ground(up) || self.parent(above)?.is_none() && !self.has_ground() {
                return None;
            }
            let held = matches!(up, Ref::New(_))
                || *known.entry(up).or_insert_with(|| {
                    self.pieces(up).is_some_and(|own| {
                        let mut corners = own.iter().flat_map(|(_, _, at)| at);
                        corners.all(|&p| c.past(p) <= EDGE_MM)
                    })
                });
            if !held {
                return Some(up);
            }
            at = up;
        }
        None
    }

    /// Whether the world has an open ground: a thing of that kind right in it.
    fn has_ground(&self) -> bool {
        let tree = self.tree;
        let in_it = tree.children(tree.root()).into_iter().flatten();
        in_it
            .filter_map(|&h| tree.node(h))
            .any(|n| self.is_ground(Ref::Node(n.id())))
    }

    fn is_ground(&self, r: Ref) -> bool {
        self.kind(r)
            .is_some_and(|k| crate::arrival::is_ground(k.as_str()))
    }
}

fn is_empty(v: &Value) -> bool {
    matches!(v, Value::Map(m) if m.is_empty())
}

/// The rows of a field that holds rows, none for a field that is not there; `None` for another value.
fn rows(v: Option<&Value>) -> Option<std::vec::IntoIter<&[Value]>> {
    let Some(v) = v else {
        return Some(Vec::new().into_iter());
    };
    let Value::Array(rows) = v else { return None };
    let rows: Option<Vec<&[Value]>> = rows
        .iter()
        .map(|r| match r {
            Value::Array(r) => Some(r.as_slice()),
            _ => None,
        })
        .collect();
    Some(rows?.into_iter())
}

/// The points `[x, z]` (mm) of an outline or a line, µm, at the height `y` (µm: a tilted thing has them where their
/// height puts them); `None` when one cannot be read.
fn ring(v: &Value, y: i64) -> Option<Vec<Vec3>> {
    rows(Some(v))?
        .map(|p| match p {
            [x, z, ..] => Some(Vec3::new(um(x)?, y, um(z)?)),
            _ => None,
        })
        .collect()
}

/// `points` of `frame` in the root's.
fn corners((at, turn): Frame, points: &[Vec3]) -> Option<Vec<[i64; 2]>> {
    let there = |p: &Vec3| at.plus(turn.rotate(*p).ok()?).ok();
    let there = points.iter().map(|p| there(p).map(|p| [p.x, p.z]));
    there.collect()
}

/// The ground that a line (µm) of `frame` covers, `width` mm wide, as pieces in the root's frame: four corners for
/// each of its stretches, with flat ends. A `round` one, water, is all that lies within half its width of its line, so a
/// square about each of its points; and so is a line of no length.
fn wide(frame: Frame, line: &[Vec3], width: i64, round: bool) -> Option<Vec<Vec<[i64; 2]>>> {
    let half = width.abs() * 500;
    if round || line.iter().all(|p| *p == line[0]) {
        // An area's edges lie along the axes, so the square reaches as far over them as the circle in it.
        let about = |[x, z]: [i64; 2]| {
            let (x0, x1) = (x.checked_sub(half)?, x.checked_add(half)?);
            let (z0, z1) = (z.checked_sub(half)?, z.checked_add(half)?);
            Some(vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]])
        };
        return corners(frame, line)?.into_iter().map(about).collect();
    }
    let stretch = |ends: &[Vec3]| {
        let [a, b] = [ends[0], ends[1]];
        let (dx, dz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
        // One of no length between others (a ladder's foot, given twice) covers nothing that they do not.
        let long = (dx * dx + dz * dz).isqrt().max(1);
        // At most `half` each way, so it fits.
        let across = |d: i128| (d * i128::from(half) / long) as i64;
        let side = Vec3::new(across(-dz), 0, across(dx));
        let [a0, b0] = [a.minus(side).ok()?, b.minus(side).ok()?];
        corners(frame, &[a.plus(side).ok()?, b.plus(side).ok()?, b0, a0])
    };
    line.windows(2).map(stretch).collect()
}

/// Refuses a piece of `things` (each with the operation that last wrote it) that reaches over the edge of `c` as `left`
/// has it, on its way too, unless it stood just there in the world before the edit; and what the world alone writes of a
/// thing under way, unless it says so already or that it is not.
fn inside(c: &Claim, left: &Left<'_>, things: &BTreeMap<Ref, usize>) -> Result<(), Refused> {
    let (none, still, same) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let before = Left {
        tree: left.tree,
        placed: &none,
        moved: &still,
        shapes: &same,
    };
    let (mut goes, mut went) = (Goings::new(), Goings::new());
    let mut covered = BTreeMap::new();
    for (&r, &op) in things {
        if matches!(r, Ref::New(_))
            && let Some(house) = left.in_another(c, r, &mut covered)
        {
            let why = format!(
                "{} would be in {}, which is not all inside {}; next: put it into something that is, or on the ground",
                super::ref_text(r),
                super::ref_text(house),
                c.show()
            );
            return refuse(Some(op), "edit.outside-claim", why);
        }
        for field in [F_STEER, F_SEAT_COURSES, F_CALLS] {
            let says = left.field(r, field).filter(|v| !is_empty(v));
            if says.is_some() && says != before.field(r, field) {
                let what = super::ref_text(r);
                let why = format!(
                    "{what}: how a thing under way goes (field {field}) is the world's own to write, not {}'s; next: \
                     leave it out",
                    c.show()
                );
                return refuse(Some(op), "edit.outside-claim", why);
            }
        }
        let pieces = left.pieces(r);
        let Some(pieces) = pieces.and_then(|own| left.under_way(r, own, &mut goes)) else {
            let why = "where its pieces are cannot be read, so they are not inside";
            let why = format!("{}: {why} {}", super::ref_text(r), c.show());
            return refuse(Some(op), "edit.outside-claim", why);
        };
        let past = |corners: &[[i64; 2]]| corners.iter().map(|&p| c.past(p)).max().unwrap_or(0);
        let mut stood = None;
        for (what, k, corners) in &pieces {
            let over = past(corners);
            if over <= EDGE_MM {
                continue;
            }
            let stood: &BTreeSet<(&str, Vec<[i64; 2]>)> = stood.get_or_insert_with(|| {
                let was = match r {
                    Ref::Node(_) => before
                        .pieces(r)
                        .and_then(|own| before.under_way(r, own, &mut went))
                        .unwrap_or_default(),
                    Ref::New(_) => Vec::new(),
                };
                was.into_iter().map(|(what, _, at)| (what, at)).collect()
            });
            if stood.contains(&(*what, corners.clone())) {
                continue;
            }
            return refuse(
                Some(op),
                "edit.outside-claim",
                format!(
                    "{what} {k} of {} reaches {over} mm over the edge of {}, and {EDGE_MM} is the most; next: move it \
                     inside, or make it smaller",
                    super::ref_text(r),
                    c.show()
                ),
            );
        }
    }
    Ok(())
}

/// The open ground's tiles that an edit of a helper's has changed so far, by their places on its grid; none for one it
/// took out.
type Land = BTreeMap<[i64; 2], Option<Vec<Value>>>;

/// The place of a tile on the open ground's grid: the first two values of its row, or of a cells row.
fn tile_key(row: &Value) -> Option<[i64; 2]> {
    let [x, z] = match row {
        Value::Array(r) => [r.first()?, r.get(1)?],
        r => super::cells::key(r).ok()?,
    };
    Some([int(x)?, int(z)?])
}

/// The box (mm, on the tile) of the cells that differ between two rows of a tile `side` mm a side: `[x, z, heights,
/// classes]`, `(n + 1)²` heights of four bytes and `n²` classes of one. A height counts for each cell it is a corner of.
/// The whole tile when it was not there, is not there now, or is cut otherwise; `None` when nothing differs.
fn cells_changed(was: Option<&[Value]>, now: Option<&[Value]>, side: i64) -> Option<[i64; 4]> {
    if was == now {
        return None;
    }
    let whole = Some([0, 0, side, side]);
    fn grids(row: Option<&[Value]>) -> Option<(usize, &[u8], &[u8])> {
        let Some([_, _, Value::Bytes(heights), Value::Bytes(classes)]) = row else {
            return None;
        };
        let n = classes.len().isqrt();
        let square = n > 0 && n * n == classes.len() && heights.len() == 4 * (n + 1) * (n + 1);
        square.then_some((n, heights, classes))
    }
    let (Some((n, h0, c0)), Some((m, h1, c1))) = (grids(was), grids(now)) else {
        return whole;
    };
    if n != m {
        return whole;
    }
    let mut cells = [n, n, 0, 0];
    let mut take = |[x0, z0, x1, z1]: [usize; 4]| {
        cells = [
            cells[0].min(x0),
            cells[1].min(z0),
            cells[2].max(x1),
            cells[3].max(z1),
        ];
    };
    for (k, _) in (h0.chunks(4).zip(h1.chunks(4)).enumerate()).filter(|(_, (a, b))| a != b) {
        let (x, z) = (k % (n + 1), k / (n + 1));
        take([
            x.saturating_sub(1),
            z.saturating_sub(1),
            (x + 1).min(n),
            (z + 1).min(n),
        ]);
    }
    for (k, _) in (c0.iter().zip(c1.iter()).enumerate()).filter(|(_, (a, b))| a != b) {
        take([k % n, k / n, k % n + 1, k / n + 1]);
    }
    // Outwards to whole mm, so a cell is never taken for smaller than it is; the last one reaches the tile's edge.
    let (n, [x0, z0, x1, z1]) = (n as i64, cells.map(|v| v as i64));
    let (down, up) = (
        |v: i64| v * side / n,
        |v: i64| (v * side).div_euclid(n) + i64::from(v * side % n != 0),
    );
    Some([down(x0), down(z0), up(x1), up(z1)])
}

/// What a helper may do to the open ground itself: change its land (the height and the paint of its cells) where the
/// cells lie in the helper's area, `op` being a set or rows of its tiles, laid or taken out; `land` holds what the edit
/// wrote before. Its other fields, its place and the ground as a whole are the whole world's, and so the lead's.
fn on_the_ground(c: &Claim, left: &Left<'_>, land: &mut Land, op: &Op) -> Result<(), String> {
    let (ground, rows, all, out) = match op {
        Op::Set {
            node,
            field: F_TILES,
            to: Value::Array(rows),
        } => (*node, rows, true, false),
        Op::Rows {
            node,
            field: F_TILES,
            rows,
        } => (*node, rows, false, false),
        Op::RowsOut {
            node,
            field: F_TILES,
            rows,
        } => (*node, rows, false, true),
        _ => {
            let whose = "the open ground is the whole world's: all but its land inside the area is the lead's, not";
            return Err(format!("{whose} {}'s", c.show()));
        }
    };
    let unread = || format!("the land cannot be read, so it is not inside {}", c.show());
    let side = left.field(ground, F_TILE_SIZE).and_then(int);
    let side = side.filter(|s| (1..=FAR).contains(s)).ok_or_else(unread)?;
    let frame = left.frame(ground).ok_or_else(unread)?;
    let mut now: BTreeMap<[i64; 2], &Value> = BTreeMap::new();
    for row in rows {
        // Of two rows for one tile it could not be said which the ground is read from.
        if now.insert(tile_key(row).ok_or_else(unread)?, row).is_some() {
            return Err(unread());
        }
    }
    // One pass over the ground's tiles, which may be many: those the edit names are kept, or all of them for a set.
    let mut was: BTreeMap<[i64; 2], &[Value]> = BTreeMap::new();
    if let Some(Value::Array(tiles)) = left.field(ground, F_TILES) {
        for tile in tiles {
            if let (Some(k), Value::Array(row)) = (tile_key(tile), tile)
                && (all || now.contains_key(&k))
            {
                was.insert(k, row);
            }
        }
    }
    let mut keys: BTreeSet<[i64; 2]> = now.keys().copied().collect();
    if all {
        keys.extend(was.keys().chain(land.keys()));
    }
    for k in keys {
        let before = match land.get(&k) {
            Some(written) => written.as_deref(),
            None => was.get(&k).copied(),
        };
        let patched;
        let after = match now.get(&k) {
            None => None,
            // Named to be taken out: the whole tile goes.
            Some(_) if out => None,
            Some(Value::Array(row)) => Some(row.as_slice()),
            Some(cells) => {
                let before = before.ok_or_else(unread)?;
                patched = super::cells::apply(before, cells).map_err(|_| unread())?;
                Some(patched.as_slice())
            }
        };
        let Some([x0, z0, x1, z1]) = cells_changed(before, after, side) else {
            continue;
        };
        let at = |v: i64, on: i64| on.checked_mul(side)?.checked_add(v)?.checked_mul(1000);
        let point = |(x, z): (i64, i64)| Some(Vec3::new(at(x, k[0])?, 0, at(z, k[1])?));
        let ring = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(point);
        let ring: Option<Vec<Vec3>> = ring.into_iter().collect();
        let ring = ring.and_then(|r| corners(frame, &r)).ok_or_else(unread)?;
        let over = ring.iter().map(|&p| c.past(p)).max().unwrap_or(0);
        if over > EDGE_MM {
            return Err(format!(
                "the land it changes on tile {} {} reaches {over} mm over the edge of {}, and {EDGE_MM} is the most; \
                 next: end it a cell inside the edge",
                k[0],
                k[1],
                c.show()
            ));
        }
        let after = after.map(<[Value]>::to_vec);
        land.insert(k, after);
    }
    Ok(())
}

/// `node` and everything in it, on the copy and placed in this batch.
fn with_all_in(tree: &Tree, placed: &BTreeMap<u64, Placed>, node: Ref) -> Vec<Ref> {
    let (mut all, mut stack) = (Vec::new(), vec![node]);
    while let Some(r) = stack.pop() {
        all.push(r);
        if let Ref::Node(id) = r
            && let Some(cs) = tree.handle(id).and_then(|h| tree.children(h))
        {
            let nodes = cs.iter().filter_map(|c| tree.node(*c));
            stack.extend(nodes.map(|n| Ref::Node(n.id())));
        }
        let of = placed.iter().filter(|(_, x)| x.parent == r);
        stack.extend(of.map(|(n, _)| Ref::New(*n)));
    }
    all
}

/// Whether `field` says where a thing's pieces are ([`Left::pieces`]) and where they go ([`Left::under_way`]), or, with
/// its slots, where what is in it is.
fn lays_out(field: u64) -> bool {
    reshapes(field)
        || reach::has_shape(field)
        || matches!(
            field,
            F_SLOTS
                | F_LINE_WIDTH
                | F_PLACE_OF
                | F_STAIRS
                | F_DOORWAYS
                | F_COURSE
                | F_STEER
                | F_SEAT_COURSES
                | F_CALLS
        )
}

/// The things whose pieces are elsewhere once `field` of `node` is written: the thing itself, or, with its slots or its
/// course, what is in it too.
fn laid_by(tree: &Tree, placed: &BTreeMap<u64, Placed>, node: Ref, field: u64) -> Vec<Ref> {
    match matches!(field, F_SLOTS | F_COURSE) {
        true => with_all_in(tree, placed, node),
        false => vec![node],
    }
}

/// What stands for the ids of the links that `edit` makes, which its commit mints: an id, for a number could be read as
/// a slot's or a length, and one that no row the edit lays or takes out begins with, for rows are told apart by their
/// first two values.
fn unnamed(edit: &Edit) -> Value {
    let scope = Scope([0; 16]);
    let mut named = BTreeSet::new();
    for op in &edit.ops {
        let (Op::Rows { rows, .. } | Op::RowsOut { rows, .. }) = op else {
            continue;
        };
        for row in rows {
            let first = match row {
                Value::Array(row) => row.first(),
                cells => super::cells::key(cells).ok().map(|[first, _]| first),
            };
            if let Some(Ok(id)) = first.map(crate::effects::read_id)
                && id.scope() == scope
            {
                named.insert(id.counter());
            }
        }
    }
    let free = (0..).find(|n| !named.contains(n));
    let id = free.and_then(|n| Id::new(scope, n));
    id.map_or(Value::Uint(0), |id| id.to_value())
}

/// The field `now` with the `rows` of `op` laid in it, or without those that they name; `None` when it cannot be read.
fn rows_made(op: &Op, now: Option<&Value>, rows: &[Value]) -> Option<Value> {
    match op {
        Op::RowsOut { .. } => {
            let left = super::rows_out(now, rows).ok()?;
            Some(super::rows_left(now, &left))
        }
        _ => super::merged_rows(now, rows),
    }
}

/// The node that owns `link`.
fn owner_of(tree: &Tree, link: Id) -> Option<Ref> {
    let (_, ends, owner, _) = tree.link(link)?;
    Some(Ref::Node(ends[usize::from(owner == End::Second)]))
}

/// The claim check (see the module's notes). Runs after the structure checks, so every node it names is there.
pub(crate) fn judge(edit: &Edit, copy: &Replica) -> Result<(), Refused> {
    let tree = copy.tree();
    let root = tree.node(tree.root()).map(|n| n.id());
    let is_root = |r: Ref| matches!(r, Ref::Node(id) if Some(id) == root);
    // The root's own fields first: a plan or claim list that would not read is refused whatever else.
    let own = |field: &u64| [F_CLAIMS, F_DISTRICTS, F_ZONES].contains(field);
    // As this edit has made them so far: its rows go into the list that it leaves, not into the one before it.
    let mut made: BTreeMap<u64, Value> = BTreeMap::new();
    for (i, op) in edit.ops.iter().enumerate() {
        // A link's row is no claim, plan or zone.
        if let Op::Link {
            ends,
            owner,
            field,
            bare: false,
            ..
        } = op
            && own(field)
            && let Ref::Node(id) = ends[usize::from(*owner == crate::world_model::End::Second)]
            && Some(id) == root
        {
            return refuse(
                Some(i),
                "edit.link",
                "the world's claims, plans and zones are set or given rows, never a link's row",
            );
        }
        // A rows operation (#3728) writes the whole field too: what it would make there is checked the same way.
        let (id, field) = match op {
            Op::Set {
                node: Ref::Node(id),
                field,
                ..
            }
            | Op::Rows {
                node: Ref::Node(id),
                field,
                ..
            }
            | Op::RowsOut {
                node: Ref::Node(id),
                field,
                ..
            } if Some(*id) == root && [F_CLAIMS, F_DISTRICTS, F_ZONES].contains(field) => {
                (*id, *field)
            }
            _ => continue,
        };
        let to = match op {
            Op::Set { to, .. } => to.clone(),
            Op::Rows { rows, .. } | Op::RowsOut { rows, .. } => {
                let now = made.get(&field).or_else(|| fields_of(tree, id).get(&field));
                // Not a field of rows: the structure check has refused it already.
                let Some(to) = rows_made(op, now, rows) else {
                    continue;
                };
                to
            }
            _ => continue,
        };
        let (bad, why) = match field {
            F_CLAIMS => ("edit.claim-malformed", read_claims(&to).err()),
            F_DISTRICTS => ("edit.district-malformed", read_districts(&to).err()),
            F_ZONES => ("edit.zone-malformed", read_zones(&to).err()),
            _ => continue,
        };
        if let Some(why) = why {
            return refuse(Some(i), bad, why);
        }
        made.insert(field, to);
    }
    let claims = live(copy);
    let mine = match &edit.claim {
        None => None,
        Some(c) => match claims.iter().find(|x| &x.id == c) {
            Some(x) => Some(x),
            None => {
                return refuse(
                    None,
                    "edit.claim-unknown",
                    format!("no live claim {}: build claims lists them", c.as_str()),
                );
            }
        },
    };
    if claims.is_empty() {
        return Ok(());
    }
    // Nodes placed in this batch, by their batch name.
    let mut placed: BTreeMap<u64, Placed> = BTreeMap::new();
    // A helper's edit, judged as the whole of it leaves things ([`inside`]): what it moves, what it writes on nodes of
    // the copy that lays them out, and each thing it places, moves or reshapes, with the last operation that does; the
    // walls it has cut doorways in, by their doors; and the land it has changed.
    let helped = mine
        .filter(|c| matches!(edit.actor, crate::effects::Actor::Creator(a) if c.helper == Some(a)));
    let mut moved: BTreeMap<Id, Stand> = BTreeMap::new();
    let mut shapes: BTreeMap<(Id, u64), Value> = BTreeMap::new();
    let mut things: BTreeMap<Ref, usize> = BTreeMap::new();
    let mut cut: BTreeMap<Ref, Cut> = BTreeMap::new();
    let mut land = Land::new();
    let link = helped.map_or(Value::Uint(0), |_| unnamed(edit));
    // Each node's doorway link (its field 7) as the batch leaves it: removing the node unlinks that doorway and
    // rewrites its owning end's rows (`sim::edit`), so a removal touches the owner too (#3934 review).
    let mut aimed: BTreeMap<Ref, Value> = BTreeMap::new();
    let doorway_of = |aimed: &BTreeMap<Ref, Value>, r: Ref| {
        let link = aimed.get(&r).cloned().or_else(|| match r {
            Ref::Node(id) => tree
                .handle(id)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&DOOR_LINK).cloned()),
            Ref::New(_) => None,
        })?;
        let link = crate::effects::read_id(&link).ok()?;
        let (ty, [owner, _], ..) = tree.link(link)?;
        (ty.as_str() == DOORWAY).then_some((Ref::Node(owner), link))
    };
    // A helper's door is of a doorway inside its area: its owning end, as for a door that goes, and its own middle.
    let door_points = |left: &Left<'_>, aimed: &BTreeMap<Ref, Value>, r: Ref| {
        let Some((owner, link)) = doorway_of(aimed, r) else {
            return Vec::new();
        };
        let mut points = points_of(tree, left.placed, owner);
        points.push(left.doorway(owner, link));
        points
    };
    for (i, op) in edit.ops.iter().enumerate() {
        let mut t = Touch::default();
        let add = |t: &mut Touch, ps: Vec<Option<Vec3>>| {
            for p in ps {
                match p {
                    Some(p) => t.points.push(p),
                    None => t.lost = true,
                }
            }
        };
        let left = Left {
            tree,
            placed: &placed,
            moved: &moved,
            shapes: &shapes,
        };
        if let Op::Set { node, field, to } = op
            && *field == DOOR_LINK
        {
            // The doorway that it leaves, and the one that it is given.
            if helped.is_some() {
                add(&mut t, door_points(&left, &aimed, *node));
            }
            aimed.insert(*node, to.clone());
            if helped.is_some() {
                add(&mut t, door_points(&left, &aimed, *node));
            }
        }
        if let Some(c) = helped {
            let ground = match op {
                Op::Place { kind, .. } => crate::arrival::is_ground(kind.as_str()),
                Op::Set { node, .. }
                | Op::Rows { node, .. }
                | Op::RowsOut { node, .. }
                | Op::Move { node, .. }
                | Op::Remove { node } => left.is_ground(*node),
                // Gates and stairs that lead off the ground have their rows on it.
                Op::Link {
                    ends,
                    owner,
                    field,
                    bare,
                    ..
                } => {
                    let row = !*bare && !matches!(*field, F_STAIRS | F_DOORWAYS);
                    row && left.is_ground(ends[usize::from(*owner == End::Second)])
                }
                Op::LinkOut { link, field } => {
                    let row = !matches!(*field, F_STAIRS | F_DOORWAYS);
                    row && owner_of(tree, *link).is_some_and(|at| left.is_ground(at))
                }
                Op::Doorway { wall, .. } => left.is_ground(*wall),
            };
            if ground && let Err(why) = on_the_ground(c, &left, &mut land, op) {
                return refuse(Some(i), "edit.outside-claim", why);
            }
        }
        match op {
            Op::Place {
                name,
                kind,
                parent,
                at,
                fields,
                ..
            } => {
                placed.insert(
                    *name,
                    Placed {
                        kind: kind.clone(),
                        parent: *parent,
                        slot: at.slot,
                        position: at.position,
                        orientation: at.orientation,
                        fields: fields.clone(),
                        shift: Some(Vec3::ZERO),
                    },
                );
                if let Some(v) = fields.get(&DOOR_LINK) {
                    aimed.insert(Ref::New(*name), v.clone());
                }
                add(&mut t, points_of(tree, &placed, Ref::New(*name)));
                things.insert(Ref::New(*name), i);
                if helped.is_some() {
                    let left = Left {
                        tree,
                        placed: &placed,
                        moved: &moved,
                        shapes: &shapes,
                    };
                    add(&mut t, door_points(&left, &aimed, Ref::New(*name)));
                }
            }
            Op::Move { node, at: spot } => {
                // Everything below the moved node moves with it: each one's points before and after (#3879 review).
                let below = with_all_in(tree, &placed, *node);
                for r in &below {
                    add(&mut t, points_of(tree, &placed, *r));
                }
                match node {
                    Ref::Node(id) => {
                        let m = (*id, spot.slot, spot.position, spot.orientation);
                        moved.insert(*id, (spot.slot, spot.position, spot.orientation));
                        for r in &below {
                            match r {
                                Ref::Node(d) => {
                                    add(&mut t, node_points(tree, *d, fields_of(tree, *d), Some(m)))
                                }
                                // A node placed in this batch on one that moves is carried as its spot is.
                                Ref::New(n) => {
                                    if let Some(x) = placed.get_mut(n)
                                        && let Ref::Node(p) = x.parent
                                    {
                                        let now = crate::select::to_root_point_moved(
                                            tree, p, x.position, m,
                                        );
                                        let was = crate::select::to_root_point(tree, p, x.position);
                                        x.shift = x
                                            .shift
                                            .zip(now.zip(was).and_then(|(a, b)| a.minus(b).ok()))
                                            .and_then(|(s, d)| s.plus(d).ok());
                                    }
                                }
                            }
                        }
                    }
                    Ref::New(n) => {
                        if let Some(x) = placed.get_mut(n) {
                            x.slot = spot.slot;
                            x.position = spot.position;
                            x.orientation = spot.orientation;
                        }
                    }
                }
                for r in below.iter().filter(|r| matches!(r, Ref::New(_))) {
                    add(&mut t, points_of(tree, &placed, *r));
                }
                things.extend(below.iter().map(|r| (*r, i)));
            }
            Op::Set { node, field, to } => {
                if is_root(*node) {
                    t.root = true;
                } else {
                    // A set touches the thing where it is, and a new outline or line where that puts it (#3962).
                    add(&mut t, points_of(tree, &placed, *node));
                    if reshapes(*field) {
                        match node {
                            Ref::Node(id) => {
                                let mut f = fields_of(tree, *id).clone();
                                f.insert(*field, to.clone());
                                add(&mut t, node_points(tree, *id, &f, None));
                            }
                            Ref::New(n) => {
                                if let Some(x) = placed.get_mut(n) {
                                    x.fields.insert(*field, to.clone());
                                }
                                add(&mut t, points_of(tree, &placed, *node));
                            }
                        }
                    }
                    if helped.is_some() && lays_out(*field) {
                        write(&mut placed, &mut shapes, *node, *field, to.clone());
                        things.extend(
                            laid_by(tree, &placed, *node, *field)
                                .into_iter()
                                .map(|r| (r, i)),
                        );
                    }
                }
            }
            // A rows edit (#3956) touches the thing where it is, as a set does.
            Op::Rows { node, field, rows } | Op::RowsOut { node, field, rows } => {
                if is_root(*node) {
                    t.root = true;
                } else {
                    add(&mut t, points_of(tree, &placed, *node));
                    if helped.is_some() && lays_out(*field) {
                        let to = Left {
                            tree,
                            placed: &placed,
                            moved: &moved,
                            shapes: &shapes,
                        }
                        .field(*node, *field)
                        .and_then(|now| rows_made(op, Some(now), rows));
                        // The structure check has passed it: what it makes of the field cannot be read here.
                        t.lost |= to.is_none();
                        if let Some(to) = to {
                            write(&mut placed, &mut shapes, *node, *field, to);
                            things.extend(
                                laid_by(tree, &placed, *node, *field)
                                    .into_iter()
                                    .map(|r| (r, i)),
                            );
                        }
                    }
                }
            }
            Op::Remove { node } => {
                // The doorway's owning end is judged where it is: its outline's points when it has one (#3962).
                if let Some((owner, _)) = doorway_of(&aimed, *node) {
                    add(&mut t, points_of(tree, &placed, owner));
                }
                // Without its door the wall is closed again where the doorway was.
                if helped.is_some()
                    && let Some((wall, closed, open)) =
                        cut.remove(node).or_else(|| cut_by(tree, *node))
                {
                    let left = Left {
                        tree,
                        placed: &placed,
                        moved: &moved,
                        shapes: &shapes,
                    };
                    let now = left.field(wall, F_SOLIDS);
                    let to = now.and_then(|now| super::doorway_solids(now, &open, &closed).ok());
                    if let Some(to) = to {
                        write(&mut placed, &mut shapes, wall, F_SOLIDS, to);
                        things.insert(wall, i);
                    }
                }
                // The lead takes a thing away with all that is in it, a helper's things too, and under a claim also one
                // that only reaches into it: under none that is inside a claim. A helper takes what is all in its area.
                let reaches = mine.filter(|_| helped.is_none()).is_some_and(|c| {
                    let mut own = points_of(tree, &placed, *node).into_iter().flatten();
                    own.any(|p| c.holds(p))
                });
                let mut stack = vec![*node];
                while let Some(r) = stack.pop() {
                    if helped.is_some() || r == *node && !reaches {
                        add(&mut t, points_of(tree, &placed, r));
                    }
                    things.remove(&r);
                    if let Ref::Node(id) = r
                        && let Some(cs) = tree.handle(id).and_then(|h| tree.children(h))
                    {
                        stack.extend(
                            cs.iter()
                                .filter_map(|c| tree.node(*c))
                                .map(|n| Ref::Node(n.id())),
                        );
                    }
                    stack.extend(
                        placed
                            .iter()
                            .filter(|(_, x)| x.parent == r)
                            .map(|(n, _)| Ref::New(*n)),
                    );
                }
            }
            Op::Doorway {
                door,
                from,
                to,
                at: spot,
                wall,
                closed,
                open,
                yaw,
                width,
                ..
            } => {
                // The leaf's spot (in its owning end's axes), the leaf, the wall and both ends (#3879 review).
                add(
                    &mut t,
                    vec![point_in(
                        tree,
                        &placed,
                        *from,
                        Vec3::new(spot[0] * 1000, 0, spot[1] * 1000),
                    )],
                );
                for r in [*door, *wall, *from, *to] {
                    add(&mut t, vec![origin(tree, &placed, r)]);
                }
                t.root = is_root(*door) || is_root(*wall);
                // The wall's boxes as the opening leaves them.
                let left = Left {
                    tree,
                    placed: &placed,
                    moved: &moved,
                    shapes: &shapes,
                };
                let now = left.field(*wall, F_SOLIDS).filter(|_| helped.is_some());
                let to = now.and_then(|now| super::doorway_solids(now, closed, open).ok());
                if let Some(to) = to {
                    write(&mut placed, &mut shapes, *wall, F_SOLIDS, to);
                    things.insert(*wall, i);
                    cut.insert(*door, (*wall, closed.clone(), open.clone()));
                }
                // And its row on the end that owns it: its style, its spot, its turn and its size.
                if helped.is_some() {
                    let [x, z] = *spot;
                    let row = [0, x, z, *yaw, *width].map(crate::sky::int);
                    let to = Left {
                        tree,
                        placed: &placed,
                        moved: &moved,
                        shapes: &shapes,
                    }
                    .with_row(*from, F_DOORWAYS, &link, &row);
                    write(&mut placed, &mut shapes, *from, F_DOORWAYS, to);
                    things.insert(*from, i);
                }
            }
            Op::Link {
                ends,
                door,
                owner,
                field,
                row,
                bare,
                ..
            } => {
                // A link writes its row to the owning end and names itself on its door (#3728), and changes the
                // walkers' map at both ends, as a doorway does (#3934 review): judged as an edit of all of them.
                for end in ends {
                    add(&mut t, vec![origin(tree, &placed, *end)]);
                }
                if let Some(d) = door {
                    add(&mut t, vec![origin(tree, &placed, *d)]);
                }
                let at = ends[usize::from(*owner == End::Second)];
                // The world's own fields are the lead's by a link's row too, and as its door. Its stairs and doorways
                // alone are rows of links, each judged where it is.
                let own = !*bare && !matches!(*field, F_STAIRS | F_DOORWAYS);
                t.root = own && is_root(at) || door.is_some_and(is_root);
                if helped.is_some() && lays_out(*field) && !*bare {
                    let to = Left {
                        tree,
                        placed: &placed,
                        moved: &moved,
                        shapes: &shapes,
                    }
                    .with_row(at, *field, &link, row);
                    write(&mut placed, &mut shapes, at, *field, to);
                    let laid = laid_by(tree, &placed, at, *field);
                    things.extend(laid.into_iter().map(|r| (r, i)));
                }
            }
            // #11801: judged where the link was made: both its ends, and its row's own place.
            Op::LinkOut { link, field } => {
                let ends = tree.link(*link).map(|(_, ends, ..)| ends);
                for end in ends.into_iter().flatten() {
                    add(&mut t, vec![origin(tree, &placed, Ref::Node(end))]);
                }
                if let Some(at) = owner_of(tree, *link) {
                    let left = Left {
                        tree,
                        placed: &placed,
                        moved: &moved,
                        shapes: &shapes,
                    };
                    if helped.is_some() && *field == F_DOORWAYS {
                        add(&mut t, vec![left.doorway(at, *link)]);
                    }
                    t.root = is_root(at) && !matches!(*field, F_STAIRS | F_DOORWAYS);
                    let now = left.field(at, *field).filter(|_| helped.is_some());
                    if let Some(to) = now.map(|now| super::openings::without(now, *link)) {
                        write(&mut placed, &mut shapes, at, *field, to);
                        let laid = laid_by(tree, &placed, at, *field);
                        things.extend(laid.into_iter().map(|r| (r, i)));
                    }
                }
            }
        }
        match mine {
            Some(c) => {
                if t.root {
                    return refuse(
                        Some(i),
                        "edit.outside-claim",
                        format!("the world's own fields are the lead's, not {}'s", c.show()),
                    );
                }
                if t.lost {
                    return refuse(
                        Some(i),
                        "edit.outside-claim",
                        format!(
                            "where this is cannot be read, so it is not inside {}",
                            c.show()
                        ),
                    );
                }
                if let Some(p) = t.points.iter().find(|p| !c.holds(**p)) {
                    return refuse(
                        Some(i),
                        "edit.outside-claim",
                        format!(
                            "x {} z {} mm is outside {}",
                            p.x / 1000,
                            p.z / 1000,
                            c.show()
                        ),
                    );
                }
            }
            None => {
                if let Some((p, c)) = t
                    .points
                    .iter()
                    .find_map(|p| claims.iter().find(|c| c.holds(*p)).map(|c| (p, c)))
                {
                    return refuse(
                        Some(i),
                        "edit.claimed",
                        format!(
                            "x {} z {} mm is inside {}: edit under that claim, or release it",
                            p.x / 1000,
                            p.z / 1000,
                            c.show()
                        ),
                    );
                }
            }
        }
    }
    if let Some(c) = helped {
        let left = Left {
            tree,
            placed: &placed,
            moved: &moved,
            shapes: &shapes,
        };
        inside(c, &left, &things)?;
    }
    Ok(())
}

/// The wall that a doorway is cut in, and its boxes there without the doorway and with it.
type Cut = (Ref, Vec<Value>, Vec<Value>);

/// What the doorway of a door on the copy cut ([`super::DOOR_GEOMETRY`]).
fn cut_by(tree: &Tree, door: Ref) -> Option<Cut> {
    let Ref::Node(id) = door else { return None };
    let Value::Array(row) = fields_of(tree, id).get(&super::DOOR_GEOMETRY)? else {
        return None;
    };
    let [wall, Value::Array(closed), Value::Array(open)] = row.as_slice() else {
        return None;
    };
    let wall = Ref::Node(crate::effects::read_id(wall).ok()?);
    Some((wall, closed.clone(), open.clone()))
}

/// Writes a field of [`lays_out`] that an edit gives a thing: on one it places, or beside the copy for one there.
fn write(
    placed: &mut BTreeMap<u64, Placed>,
    shapes: &mut BTreeMap<(Id, u64), Value>,
    node: Ref,
    field: u64,
    to: Value,
) {
    match node {
        Ref::Node(id) => {
            shapes.insert((id, field), to);
        }
        Ref::New(n) => {
            if let Some(x) = placed.get_mut(&n) {
                x.fields.insert(field, to);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wire::{claim, parameters_under, read};
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn a_claim_rides_the_edit_as_parameter_two() {
        let ops = vec![Op::Remove {
            node: Ref::Node(Id::new(crate::ids::Scope([1; 16]), 2).expect("an id")),
        }];
        let c = Name::new("c:house").expect("a name");
        let p = parameters_under(&ops, Some(&c));
        assert_eq!(read(&p).expect("a batch"), ops);
        assert_eq!(claim(&p).expect("a claim"), Some(c));
        let plain = parameters_under(&ops, None);
        assert_eq!(claim(&plain).expect("none"), None);
        let mut bad = plain.clone();
        bad.insert(6, Value::Uint(7));
        assert!(read(&bad).is_err());
        bad.insert(3, Value::Uint(7));
        assert!(read(&bad).is_err());
        // A claim never stands for a batch, and an old parameter 2 is not a claim.
        let alone = BTreeMap::from([(6, Value::Text(Name::new("c:house").expect("a name")))]);
        assert!(read(&alone).is_err());
        let mut two = plain.clone();
        two.insert(2, Value::Text(Name::new("c:house").expect("a name")));
        assert!(read(&two).is_err());
    }
}
