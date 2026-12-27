//! What a creator's record says of a building (#11540): its `building` section, in the form the library's entries have
//! it (`docs/soul-actions/entry-format.md`, section 24), checked when the record is sent. A thing of the kind then gets
//! its floors, rooms, windows, doorways, doors and stairs by the code a house of the library gets them by
//! (`import_eden::placed::ops`), so what is let through here is all that code reads.
//!
//! Lengths are whole mm in the thing's own frame, its origin the middle of its foot; turns are millidegrees.
//!
//! Its walls, rails and steps are the kind's own walk boxes, `geometry.solids_mm`, up to [`SOLIDS_MOST`] of them. A record
//! with this section and no boxes is refused: the world takes a thing that has none for one closed box as large as its
//! bounds, and nobody would get in.
//!
//! - **floors**: `[{level, y, polygon, tag}]`. Level 0 is the lowest, and a level lies over all of the one below it.
//! - **rooms**: `[{id, name, floor, pose: [x, y, z, 0], height, polygon}]`, `floor` a level, `y` a floor's there, `name` a
//!   key of the record's `text`, `polygon` about the room's own middle.
//! - **openings**: `[{id, kind: door | arch | window, at: [x, z], yaw, width, height, level, from, to}]`, `from` a room,
//!   `to` a room, a floor's tag or `outside`; a window has `sill` and `inRoom: [x, y, z, turn]` in place of `to`.
//! - **stairs**: `[{id, kind: stairs | ramp, from, to, path: [[x, z]], width, y0, y1}]`, from a level to a higher one along
//!   the path's points, as many as it bends by, each end on a floor.
//! - **doors**: `[{opening, pose: [x, y, z, turn], open, scale}]`, each in one opening of kind `door`, `scale` how large it
//!   is, in thousandths of a door of the library (left out: 1000).
//!
//! Every mistake is refused by the row it stands in, whatever `ops` would pass over in silence too: [`parts`] is how many
//! parts it then makes. The limits are about twice the largest building of the library, all parts of one fit in one edit,
//! and [`FLOOR_M2_MOST`] bounds the ground that one record can have cut for walking.

use super::defined::Why;
use crate::pose::{Quat, Vec3};
use crate::rules::json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};

/// The section's name in a record.
pub const KEY: &str = "building";
/// The refusal of a section that can't be built as it stands.
pub const REFUSED: &str = "kind.building";

/// The highest level: sixteen storeys with the lowest, 0.
pub const LEVEL_MOST: i64 = 15;
/// The most rows of each list (the library's most: 223, 14, 9, 31, 4 and 7).
pub const SOLIDS_MOST: usize = 256;
pub const FLOORS_MOST: usize = 32;
pub const ROOMS_MOST: usize = 32;
pub const OPENINGS_MOST: usize = 64;
pub const STAIRS_MOST: usize = 16;
pub const DOORS_MOST: usize = 24;
/// The most points of an outline or a flight's path (the library's most: 19).
pub const POINTS_MOST: usize = 32;
/// The most square metres all the floors span together, each by the rectangle round it (the library's most: 187).
pub const FLOOR_M2_MOST: i64 = 4_000;

/// The least a storey, a room and a doorway are high, mm: a body stands in it.
pub const HIGH_LEAST: i64 = super::ways::STANDING_HEIGHT_MM;
/// The narrowest doorway and flight, mm: a standard body needs over 680, and the library's narrowest flight is 821.
pub const WAY_LEAST: i64 = 700;
/// The widest of either, mm.
pub const WAY_MOST: i64 = 20_000;
/// How small and how large a door may be, in thousandths of the library's.
pub const SCALE_LEAST: i64 = 500;
pub const SCALE_MOST: i64 = 4_000;

/// How far a doorway's middle may lie from the outline of a room it leads from or to, mm: half a thick wall (the
/// library's most: 110).
pub const WALL_MOST: i64 = 500;
/// How high over the ground the floor behind a way out lies at most, mm: a step.
pub const STEP_IN_MOST: i64 = super::place::FLAT;

/// Where an opening that leads out of the building leads.
const OUTSIDE: &str = "outside";
/// The lists of the section.
const LISTS: [&str; 5] = ["floors", "rooms", "openings", "stairs", "doors"];

type No = Result<(), Why>;

fn no<T>(why: String) -> Result<T, Why> {
    Err((REFUSED, why))
}

fn too_many<T>(list: &str, has: usize, most: usize) -> Result<T, Why> {
    Err((
        "kind.too-many",
        format!("{KEY}.{list} has {has} rows; a building has at most {most}"),
    ))
}

/// The start of a word somebody sent, so that a long one is not said back whole.
fn short(t: &str) -> String {
    t.chars().take(40).collect()
}

fn small(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'
}

/// One object of the section, and where it stands (`building.rooms.2`).
struct Row<'a> {
    at: String,
    v: &'a Json,
}

impl<'a> Row<'a> {
    /// The rows of list `key`, each with all the words `must` and else none but `may`.
    fn all(
        s: &'a Json,
        key: &str,
        most: usize,
        must: &[&str],
        may: &[&str],
    ) -> Result<Vec<Row<'a>>, Why> {
        let rows = match s.get(key) {
            None => &[],
            Some(v) => match v.arr() {
                Some(rows) => rows,
                None => return no(format!("{KEY}.{key} is a list")),
            },
        };
        if rows.len() > most {
            return too_many(key, rows.len(), most);
        }
        let mut out = Vec::new();
        for (k, v) in rows.iter().enumerate() {
            let at = format!("{KEY}.{key}.{k}");
            let Some(o) = v.obj() else {
                return no(format!("{at} is an object with {}", must.join(", ")));
            };
            if let Some(w) = must.iter().find(|w| v.get(w).is_none()) {
                return no(format!("{at} has no {w}; it says {}", must.join(", ")));
            }
            if let Some((w, _)) = o
                .iter()
                .find(|(w, _)| !must.contains(&w.as_str()) && !may.contains(&w.as_str()))
            {
                return no(format!(
                    "{at}.{} is nothing it says; it says {}",
                    short(w),
                    [must, may].concat().join(", ")
                ));
            }
            out.push(Row { at, v });
        }
        Ok(out)
    }

    fn has(&self, key: &str) -> bool {
        self.v.get(key).is_some()
    }

    fn text(&self, key: &str) -> Result<&'a str, Why> {
        match self.v.get(key).and_then(Json::str) {
            Some(t) => Ok(t),
            None => no(format!("{}.{key} is a word", self.at)),
        }
    }

    /// A short plain word, as the parts of a building name each other by.
    fn word(&self, key: &str) -> Result<&'a str, Why> {
        let t = self.text(key)?;
        if t.len() <= 32 && t.starts_with(|c: char| c.is_ascii_lowercase()) && t.bytes().all(small)
        {
            return Ok(t);
        }
        no(format!(
            "{}.{key} {:?} is no name here: a small letter first, then small letters, digits, - and _, 32 at most",
            self.at,
            short(t)
        ))
    }

    fn whole(&self, key: &str, least: i64, most: i64) -> Result<i64, Why> {
        whole(self.v.get(key), least, most, &format!("{}.{key}", self.at))
    }

    /// The `N` whole numbers of `key`.
    fn numbers<const N: usize>(&self, key: &str) -> Result<[i64; N], Why> {
        numbers(self.v.get(key), &format!("{}.{key}", self.at))
    }

    /// The points `[x, z]` of `key`, `least` to [`POINTS_MOST`], no two in a row the same.
    fn points(&self, key: &str, least: usize) -> Result<Vec<[i64; 2]>, Why> {
        let at = format!("{}.{key}", self.at);
        let rows = self.v.get(key).and_then(Json::arr).unwrap_or(&[]);
        if !(least..=POINTS_MOST).contains(&rows.len()) {
            return no(format!("{at} is {least} to {POINTS_MOST} points [x, z]"));
        }
        let mut points = Vec::new();
        for (k, p) in rows.iter().enumerate() {
            let p = numbers(Some(p), &format!("{at}.{k}"))?;
            if points.last() == Some(&p) {
                return no(format!("{at}.{k} is the point before it again"));
            }
            points.push(p);
        }
        Ok(points)
    }

    /// An outline: a ring that encloses something and never crosses itself, its first point not said again at its end.
    fn ring(&self, key: &str) -> Result<Vec<[i64; 2]>, Why> {
        let ring = self.points(key, 3)?;
        let at = format!("{}.{key}", self.at);
        if ring.first() == ring.last() {
            return no(format!(
                "{at} ends on its first point; leave the last one out"
            ));
        }
        match crossing(&ring) {
            Some((a, b)) => no(format!(
                "{at} crosses itself: its side from point {a} meets the one from point {b}; name its corners in order \
                 round it"
            )),
            None => Ok(ring),
        }
    }
}

fn whole(v: Option<&Json>, least: i64, most: i64, at: &str) -> Result<i64, Why> {
    let Some(Json::Int(n)) = v else {
        return no(format!("{at} is a whole number from {least} to {most}"));
    };
    match i64::try_from(*n) {
        Ok(n) if (least..=most).contains(&n) => Ok(n),
        _ => no(format!(
            "{at} is {n}; it is a whole number from {least} to {most}"
        )),
    }
}

/// `N` whole numbers, each within [`super::defined::BOUNDS_MOST_MM`] either way, so that nothing worked out from them
/// here overflows.
fn numbers<const N: usize>(v: Option<&Json>, at: &str) -> Result<[i64; N], Why> {
    let most = super::defined::BOUNDS_MOST_MM;
    let rows = v.and_then(Json::arr).unwrap_or(&[]);
    if rows.len() != N {
        return no(format!("{at} is {N} whole numbers"));
    }
    let mut out = [0; N];
    for (k, n) in rows.iter().enumerate() {
        out[k] = whole(Some(n), -most, most, &format!("{at}.{k}"))?;
    }
    Ok(out)
}

type Point = [i64; 2];

/// Which side of the line from `a` to `b` the point `c` is on: 0 for on it.
fn turn(a: Point, b: Point, c: Point) -> i64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).signum()
}

/// Whether `p` lies on the side from `a` to `b`.
fn on(a: Point, b: Point, p: Point) -> bool {
    turn(a, b, p) == 0 && (0..2).all(|i| (a[i].min(b[i])..=a[i].max(b[i])).contains(&p[i]))
}

/// The first two sides of `ring` that meet where they should not, by the points they start from. A ring that encloses
/// nothing has two that fold back over each other.
fn crossing(ring: &[Point]) -> Option<(usize, usize)> {
    let n = ring.len();
    let side = |k: usize| (ring[k], ring[(k + 1) % n]);
    for a in 0..n {
        for b in a + 1..n {
            let ((p, q), (r, s)) = (side(a), side(b));
            let met = if b == a + 1 {
                // They share the corner `q`, which is `r`.
                on(p, q, s) || on(r, s, p)
            } else if a == 0 && b == n - 1 {
                on(p, q, r) || on(r, s, q)
            } else {
                turn(p, q, r) * turn(p, q, s) < 0 && turn(r, s, p) * turn(r, s, q) < 0
                    || [r, s].iter().any(|c| on(p, q, *c))
                    || [p, q].iter().any(|c| on(r, s, *c))
            };
            if met {
                return Some((a, b));
            }
        }
    }
    None
}

/// Whether `p` lies in `ring` or on its edge.
fn inside(ring: &[Point], p: Point) -> bool {
    let mut odd = false;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if on(*a, *b, p) {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && (turn(*a, *b, p) > 0) == (b[1] > a[1]) {
            odd = !odd;
        }
    }
    odd
}

/// Whether `p` lies within `most` of a side of `ring`.
fn near(ring: &[Point], p: Point, most: i64) -> bool {
    let most = i128::from(most).pow(2);
    ring.iter().zip(ring.iter().cycle().skip(1)).any(|(a, b)| {
        let to = |q: &Point| [i128::from(q[0] - a[0]), i128::from(q[1] - a[1])];
        let (side, at) = (to(b), to(&p));
        let long = side[0].pow(2) + side[1].pow(2);
        let along = side[0] * at[0] + side[1] * at[1];
        if along <= 0 {
            at[0].pow(2) + at[1].pow(2) <= most
        } else if along >= long {
            (at[0] - side[0]).pow(2) + (at[1] - side[1]).pow(2) <= most
        } else {
            (side[0] * at[1] - side[1] * at[0]).pow(2) <= most * long
        }
    })
}

/// The bounds `[w, h, d]` a record states.
struct Bounds([i64; 3]);

impl Bounds {
    fn plan(&self, p: Point, at: &str) -> No {
        let [w, _, d] = self.0;
        if 2 * p[0].abs() <= w && 2 * p[1].abs() <= d {
            return Ok(());
        }
        no(format!(
            "{at} [{}, {}] lies outside geometry.bounds_mm: x to {} and z to {} either way",
            p[0],
            p[1],
            w / 2,
            d / 2
        ))
    }

    fn height(&self, y: i64, at: &str) -> No {
        let h = self.0[1];
        if (0..=h).contains(&y) {
            return Ok(());
        }
        no(format!(
            "{at} {y} lies outside geometry.bounds_mm: from 0 to {h}"
        ))
    }
}

/// Whether `entry` says what a building of it holds.
pub fn has(entry: &Json) -> bool {
    entry.get(KEY).is_some()
}

/// How many places and links the parts of a building of `entry` are, for one whose section was read ([`check`]): a floor for
/// each level, each room, opening and stair, and each door.
pub fn parts(entry: &Json) -> usize {
    let list = |key: &str| {
        let rows = entry.get(KEY).and_then(|s| s.get(key)).and_then(Json::arr);
        rows.unwrap_or(&[])
    };
    let levels: BTreeSet<_> = list("floors")
        .iter()
        .filter_map(|f| match f.get("level") {
            Some(Json::Int(n)) => Some(*n),
            _ => None,
        })
        .collect();
    let rest = ["rooms", "openings", "stairs", "doors"];
    levels.len() + rest.iter().map(|k| list(k).len()).sum::<usize>()
}

/// The section of `entry`, checked as the module says, within the `bounds` `[w, h, d]` its geometry states. Nothing to
/// check in a record that has none.
pub fn check(entry: &Json, bounds: Option<[i64; 3]>) -> No {
    let Some(s) = entry.get(KEY) else {
        return Ok(());
    };
    let Some(all) = s.obj() else {
        return no(format!("{KEY} is an object with {}", LISTS.join(", ")));
    };
    if let Some((w, _)) = all.iter().find(|(w, _)| !LISTS.contains(&w.as_str())) {
        return no(format!(
            "{KEY}.{} is nothing a creator's building says; it says {}, its walls are geometry.solids_mm and where \
             a body sits or lies is the record's slots",
            short(w),
            LISTS.join(", ")
        ));
    }
    if entry.get("owner").and_then(Json::str) != Some("thing") {
        return no(format!("{KEY} is a thing's: its owner is \"thing\""));
    }
    // Whoever is in it would go with it.
    if entry.get("roams").is_some() || super::defined::carried_kind(entry) {
        return no(format!(
            "a record with a {KEY} stands where it is placed: it has no roams, no take form, no grip and no crew that \
             carries it"
        ));
    }
    // Two ways to be walked on would give it two floors at one place.
    let walked = ["floors", "stairs", "ladders", "deck", "border", "doorway"];
    let geometry = |w: &&&str| entry.get("geometry").is_some_and(|g| g.get(w).is_some());
    if let Some(w) = walked.iter().find(geometry) {
        return no(format!(
            "{KEY} and geometry.{w} both say how it is walked; leave geometry.{w} out and say it in {KEY}"
        ));
    }
    let Some(b) = bounds.map(Bounds) else {
        return no(format!(
            "a record with a {KEY} states geometry.bounds_mm [x, y, z] in whole mm"
        ));
    };
    solids(entry, &b)?;
    let storeys = Storeys::read(s, &b)?;
    let mut names = Names::default();
    rooms(s, &b, &storeys, &mut names)?;
    tags(&storeys, &names)?;
    let leaves = openings(s, &b, &storeys, &mut names)?;
    stairs(s, &b, &storeys, &mut names)?;
    doors(s, &b, &leaves)
}

/// Each row is read by [`super::defined::solids_of`]'s rule before: seven whole numbers, its top over its bottom.
fn solids(entry: &Json, b: &Bounds) -> No {
    let rows = entry.get("geometry").and_then(|g| g.get("solids_mm"));
    let rows = rows.and_then(Json::arr).unwrap_or(&[]);
    if rows.is_empty() {
        return no(format!(
            "a record with a {KEY} lists its walls in geometry.solids_mm, each [x, z, half x, half z, turn, bottom, top]: \
             without them the whole of it is one closed box and nobody gets in"
        ));
    }
    if rows.len() > SOLIDS_MOST {
        return Err((
            "kind.too-many",
            format!(
                "geometry.solids_mm has {} boxes; a building has at most {SOLIDS_MOST}",
                rows.len()
            ),
        ));
    }
    for (k, r) in rows.iter().enumerate() {
        let at = format!("geometry.solids_mm.{k}");
        let [x, z, hx, hz, yaw, y0, y1] = numbers(Some(r), &at)?;
        b.height(y0, &format!("{at}: its bottom"))?;
        b.height(y1, &format!("{at}: its top"))?;
        for corner in [[hx, hz], [hx, -hz], [-hx, hz], [-hx, -hz]] {
            let turned = Quat::from_yaw_mdeg(yaw)
                .and_then(|q| q.rotate(Vec3::new(corner[0] * 1_000, 0, corner[1] * 1_000)));
            let Ok(c) = turned else {
                return no(format!("{at} can't be turned by {yaw}"));
            };
            // A wall ends where the building does, give or take what rounding its turn and its half sizes leaves.
            let in_by = |v: i64| (v.abs() - 2).max(0) * v.signum();
            let c = [x + c.x / 1_000, z + c.z / 1_000];
            b.plan([in_by(c[0]), in_by(c[1])], &format!("{at}: a corner of it"))?;
        }
    }
    Ok(())
}

/// A floor: its height, its outline and its tag.
struct Floor<'a> {
    y: i64,
    ring: Vec<Point>,
    tag: Option<&'a str>,
}

/// The floors of each level.
struct Storeys<'a>(BTreeMap<i64, Vec<Floor<'a>>>);

impl<'a> Storeys<'a> {
    fn read(s: &'a Json, b: &Bounds) -> Result<Self, Why> {
        let must = ["level", "y", "polygon"];
        let mut levels = BTreeMap::<i64, Vec<Floor>>::new();
        let mut spans = 0;
        for r in Row::all(s, "floors", FLOORS_MOST, &must, &["tag"])? {
            let (level, y) = (r.whole("level", 0, LEVEL_MOST)?, r.whole("y", 0, b.0[1])?);
            let ring = r.ring("polygon")?;
            for (k, p) in ring.iter().enumerate() {
                b.plan(*p, &format!("{}.polygon.{k}", r.at))?;
            }
            let span = |i: usize| {
                let of = || ring.iter().map(|p| p[i]);
                of().max().unwrap_or(0) - of().min().unwrap_or(0)
            };
            spans += span(0) * span(1);
            let tag = r.has("tag").then(|| r.word("tag")).transpose()?;
            levels
                .entry(level)
                .or_default()
                .push(Floor { y, ring, tag });
        }
        if spans > FLOOR_M2_MOST * 1_000_000 {
            return Err((
                "kind.too-large",
                format!(
                    "{KEY}.floors span {} m² together; a building's span at most {FLOOR_M2_MOST}",
                    spans / 1_000_000
                ),
            ));
        }
        if levels.is_empty() {
            return no(format!(
                "{KEY}.floors has at least one, the floor a body comes in on"
            ));
        }
        // The level below, and how high its highest floor lies.
        let mut below: Option<(i64, i64)> = None;
        for (level, floors) in &levels {
            let next = below.map_or(0, |(l, _)| l + 1);
            if *level != next {
                return no(format!(
                    "{KEY}.floors has a floor on level {level} and none on level {next}; the lowest level is 0"
                ));
            }
            let ys = || floors.iter().map(|f| f.y);
            let (low, high) = (ys().min().unwrap_or(0), ys().max().unwrap_or(0));
            if let Some((l, top)) = below
                && low < top + HIGH_LEAST
            {
                return no(format!(
                    "{KEY}.floors: level {level} lies at {low} and level {l} at {top}; a level is at least {HIGH_LEAST} \
                     over the one below it, or nobody stands under it"
                ));
            }
            below = Some((*level, high));
        }
        Ok(Storeys(levels))
    }

    fn on(&self, level: i64) -> &[Floor<'a>] {
        self.0.get(&level).map_or(&[], Vec::as_slice)
    }

    fn tagged(&self, level: i64, tag: &str) -> bool {
        self.on(level).iter().any(|f| f.tag == Some(tag))
    }
}

/// A room: the level it is on, its floor's height and its outline in the building's frame.
struct Room {
    level: i64,
    y: i64,
    ring: Vec<Point>,
}

/// The names of a building's parts, and its rooms.
#[derive(Default)]
struct Names<'a> {
    taken: BTreeSet<&'a str>,
    rooms: BTreeMap<&'a str, Room>,
}

impl<'a> Names<'a> {
    fn take(&mut self, r: &Row<'a>) -> Result<&'a str, Why> {
        let id = r.word("id")?;
        // `floor-1` is what the world calls the floor of level 1.
        if id == OUTSIDE || id.starts_with("floor-") {
            return no(format!(
                "{}.id {id} is a name the world gives; choose another",
                r.at
            ));
        }
        if !self.taken.insert(id) {
            return no(format!("{}.id {id} is another part's already", r.at));
        }
        Ok(id)
    }
}

fn rooms<'a>(s: &'a Json, b: &Bounds, storeys: &Storeys, names: &mut Names<'a>) -> No {
    let must = ["id", "name", "floor", "pose", "height", "polygon"];
    for r in Row::all(s, "rooms", ROOMS_MOST, &must, &[])? {
        let id = names.take(&r)?;
        r.word("name")?;
        let level = r.whole("floor", 0, LEVEL_MOST)?;
        let [x, y, z, turned] = r.numbers("pose")?;
        if turned != 0 {
            return no(format!("{}.pose.3 is 0: turn its polygon instead", r.at));
        }
        if !storeys.on(level).iter().any(|f| f.y == y) {
            return no(format!(
                "{}: {KEY}.floors has no floor on level {level} at {y}",
                r.at
            ));
        }
        let high = r.whole("height", HIGH_LEAST, super::defined::BOUNDS_MOST_MM)?;
        b.height(y + high, &format!("{}: its ceiling", r.at))?;
        let ring = r.ring("polygon")?;
        let ring: Vec<Point> = ring.iter().map(|p| [x + p[0], z + p[1]]).collect();
        for (k, p) in ring.iter().enumerate() {
            b.plan(*p, &format!("{}.polygon.{k}", r.at))?;
        }
        names.rooms.insert(id, Room { level, y, ring });
    }
    Ok(())
}

/// A way that leads to a tag leads to one place: a tag is on one level, and a room of that name on the same.
fn tags(storeys: &Storeys, names: &Names) -> No {
    let mut on = BTreeMap::new();
    for (level, floors) in &storeys.0 {
        for tag in floors.iter().filter_map(|f| f.tag) {
            let other = *on.entry(tag).or_insert(*level);
            if other != *level {
                return no(format!(
                    "{KEY}.floors: the tag {tag} is on level {other} and on level {level}; a tag is on one level"
                ));
            }
            if let Some(room) = names.rooms.get(tag)
                && room.level != *level
            {
                return no(format!(
                    "{KEY}.floors: the tag {tag} on level {level} is the id of a room on level {}; choose another",
                    room.level
                ));
            }
        }
    }
    Ok(())
}

/// Gives the openings a door can stand in.
fn openings<'a>(
    s: &'a Json,
    b: &Bounds,
    storeys: &Storeys,
    names: &mut Names<'a>,
) -> Result<BTreeSet<&'a str>, Why> {
    let must = [
        "id", "kind", "at", "yaw", "width", "height", "level", "from",
    ];
    let may = ["to", "sill", "inRoom"];
    let mut leaves = BTreeSet::new();
    for r in Row::all(s, "openings", OPENINGS_MOST, &must, &may)? {
        let id = names.take(&r)?;
        let level = r.whole("level", 0, LEVEL_MOST)?;
        let at = r.numbers("at")?;
        b.plan(at, &format!("{}.at", r.at))?;
        r.whole("yaw", -360_000, 360_000)?;
        let from = r.word("from")?;
        let on_level = |id: &str| names.rooms.get(id).filter(|room| room.level == level);
        let Some(room) = on_level(from) else {
            return no(format!("{}.from {from} is no room on level {level}", r.at));
        };
        match r.text("kind")? {
            "window" => {
                if r.has("to") || !r.has("inRoom") {
                    return no(format!(
                        "{}: a window has inRoom [x, y, z, turn], its place in its room, and no to",
                        r.at
                    ));
                }
                r.numbers::<4>("inRoom")?;
                r.whole("width", 1, WAY_MOST)?;
                r.whole("height", 1, b.0[1].max(1))?;
                if r.has("sill") {
                    r.whole("sill", 0, b.0[1])?;
                }
                continue;
            }
            "door" => {
                leaves.insert(id);
            }
            "arch" => {}
            _ => return no(format!("{}.kind is door, arch or window", r.at)),
        }
        if r.has("sill") || r.has("inRoom") || !r.has("to") {
            return no(format!(
                "{}: a way through has to, where it leads: a room, a floor's tag or {OUTSIDE}; sill and inRoom are a \
                 window's",
                r.at
            ));
        }
        r.whole("width", WAY_LEAST, WAY_MOST)?;
        r.whole("height", HIGH_LEAST, WAY_MOST)?;
        let to = r.word("to")?;
        for (id, room) in [(from, Some(room)), (to, on_level(to))] {
            if room.is_some_and(|room| !near(&room.ring, at, WALL_MOST)) {
                return no(format!(
                    "{}.at [{}, {}] is in no wall of room {id}: it lies within {WALL_MOST} of a side of the room's \
                     outline",
                    r.at, at[0], at[1]
                ));
            }
        }
        if to == OUTSIDE {
            // The open ground lies at the lowest level: a way out higher up is a fall.
            if level != 0 {
                return no(format!(
                    "{}: a way out on level {level} leads into the air; give the balcony a floor with a tag and lead to \
                     that",
                    r.at
                ));
            }
            if room.y > STEP_IN_MOST {
                return no(format!(
                    "{}: the floor of {from} lies {} over the ground outside; a body steps up {STEP_IN_MOST} at most",
                    r.at, room.y
                ));
            }
        } else if to == from || on_level(to).is_none() && !storeys.tagged(level, to) {
            return no(format!(
                "{}.to {to} is no other room and no floor's tag on level {level}, nor {OUTSIDE}",
                r.at
            ));
        }
    }
    Ok(leaves)
}

fn stairs<'a>(s: &'a Json, b: &Bounds, storeys: &Storeys, names: &mut Names<'a>) -> No {
    let must = ["id", "kind", "from", "to", "path", "width", "y0", "y1"];
    for r in Row::all(s, "stairs", STAIRS_MOST, &must, &[])? {
        names.take(&r)?;
        if !["stairs", "ramp"].contains(&r.text("kind")?) {
            return no(format!("{}.kind is stairs or ramp", r.at));
        }
        let from = r.whole("from", 0, LEVEL_MOST)?;
        let to = r.whole("to", 0, LEVEL_MOST)?;
        if to <= from {
            return no(format!("{} goes up: to is a higher level than from", r.at));
        }
        r.whole("width", WAY_LEAST, WAY_MOST)?;
        let path = r.points("path", 2)?;
        for (k, p) in path.iter().enumerate() {
            b.plan(*p, &format!("{}.path.{k}", r.at))?;
        }
        let (y0, y1) = (r.whole("y0", 0, b.0[1])?, r.whole("y1", 0, b.0[1])?);
        for (end, level, y, p) in [
            ("first", from, y0, path[0]),
            ("last", to, y1, path[path.len() - 1]),
        ] {
            let mut floors = storeys.on(level).iter();
            if !floors.any(|f| f.y == y && inside(&f.ring, p)) {
                return no(format!(
                    "{}: its {end} point [{}, {}] lies on no floor of level {level} at {y}",
                    r.at, p[0], p[1]
                ));
            }
        }
        let run: i64 = path
            .windows(2)
            .map(|p| ((p[1][0] - p[0][0]).pow(2) + (p[1][1] - p[0][1]).pow(2)).isqrt())
            .sum();
        if run < y1 - y0 {
            return no(format!(
                "{} rises {} over {run} along its path; a flight is at least as long as it is high",
                r.at,
                y1 - y0
            ));
        }
    }
    Ok(())
}

fn doors(s: &Json, b: &Bounds, leaves: &BTreeSet<&str>) -> No {
    let mut taken = BTreeSet::new();
    let may = ["open", "scale"];
    for r in Row::all(s, "doors", DOORS_MOST, &["opening", "pose"], &may)? {
        let opening = r.word("opening")?;
        if !leaves.contains(opening) {
            return no(format!(
                "{}.opening {opening} is no opening of kind door",
                r.at
            ));
        }
        if !taken.insert(opening) {
            return no(format!("{}.opening {opening} has a door already", r.at));
        }
        let [x, y, z, _] = r.numbers("pose")?;
        b.plan([x, z], &format!("{}.pose", r.at))?;
        b.height(y, &format!("{}.pose.1", r.at))?;
        if r.has("open") && !matches!(r.v.get("open"), Some(Json::Bool(_))) {
            return no(format!("{}.open is true or false", r.at));
        }
        if r.has("scale") {
            r.whole("scale", SCALE_LEAST, SCALE_MOST)?;
        }
    }
    Ok(())
}
