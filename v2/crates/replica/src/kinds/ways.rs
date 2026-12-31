//! What a kind's entry says a thing of it is walked on and up (racks T9, T6): `geometry.floors`, `geometry.stairs` and
//! `geometry.ladders` (`docs/soul-actions/entry-format.md`, section 7). A thing placed of the kind gets them as a
//! building's are given from a world's facts: a floor child per floor, and a stair or ladder row from the ground's
//! level to the floor its top is at, or to a level of its own with no floor to stand on (a flight's top then lands on
//! the floor it meets at its height: a deck's). Every length is whole mm in the thing's own frame.
//!
//! - **A floor** `{top_mm, size_mm: [x, z], at_mm: [x, z], while_joined}`: a rectangle `size_mm` about `at_mm` (the
//!   thing's origin when left out) at height `top_mm`. With `while_joined: true` it is ground only while a part of the
//!   same assembly lies under its middle, that part's top at its height: read by `sim::ground::scene::braced`. A
//!   standing place is declared only [`STANDING_HEIGHT_MM`] or more above the ground or the thing's floor under it (a
//!   body fits under it); a ladder may still reach a lower level.
//! - **A stair** `{from_mm: [x, z], to_mm: [x, z], bottom_mm, top_mm, width_mm}`: a flight from its foot to its top.
//! - **A ladder** `{face, at_mm, bottom_mm, top_mm, width_mm, run_mm}`: a ladder up the thing's `front` (+z) or `back`
//!   (-z) face, `at_mm` along x (0 when left out), from `run_mm` (600 when left out) out from that face to the face;
//!   `width_mm` 600 when left out.
//!
//! Floors that stand only while a state of the thing says so ([`super::follows`]) are read with them, last.
//!
//! In the kind's hash they are section 7's keys 4, 5 and 6, each a list of rows of whole mm ([`Ways::diag`]).

use crate::rules::json::Value;

/// A floor a thing holds of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floor {
    pub top: i64,
    pub size: [i64; 2],
    pub at: [i64; 2],
    pub while_joined: bool,
}

impl Floor {
    /// The floor `f` states, or why it can't be read; `row` names it.
    pub(super) fn read(f: &Value, row: &str) -> Result<Floor, String> {
        let what = |p: &str| format!("{row}: {p}");
        let size = pair(f.get("size_mm"), &what("size_mm"))?;
        if size[0] <= 0 || size[1] <= 0 {
            return Err(what("size_mm is above 0 each way"));
        }
        Ok(Floor {
            top: whole(f.get("top_mm"), &what("top_mm"))?,
            size,
            at: match f.get("at_mm") {
                None => [0, 0],
                v => pair(v, &what("at_mm"))?,
            },
            while_joined: f.get("while_joined").is_some_and(Value::truthy),
        })
    }
}

/// A stair a thing holds: its line from foot to top, its bottom and top heights and its width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stair {
    pub from: [i64; 2],
    pub to: [i64; 2],
    pub bottom: i64,
    pub top: i64,
    pub width: i64,
}

/// A ladder up one face of a thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ladder {
    /// +1 the front (+z), -1 the back.
    pub face: i64,
    pub at: i64,
    pub bottom: i64,
    pub top: i64,
    pub width: i64,
    pub run: i64,
    /// Its rungs, foot to top, `[x, y, z]` in the thing's frame (`holds_mm`, #5563); none when the entry gives none.
    pub holds: Vec<[i64; 3]>,
}

impl Ladder {
    /// Its line, foot to top, for a thing whose face lies `half_depth` mm from its origin: from `run` out from the face
    /// to the face.
    pub fn path(&self, half_depth: i64) -> [[i64; 2]; 2] {
        let face = self.face.saturating_mul(half_depth);
        [
            [
                self.at,
                face.saturating_add(self.face.saturating_mul(self.run)),
            ],
            [self.at, face],
        ]
    }
}

/// A top things are set down on (#10175, `geometry.tops`): a rectangle `size` about `at` at height `top`, mm, in the
/// thing's own frame, as it is drawn. It is no floor: nobody walks on it, and it is no box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Top {
    pub top: i64,
    pub size: [i64; 2],
    pub at: [i64; 2],
}

impl Top {
    /// The tops `entry` states, or why one cannot be read, in a floor's words (`geometry.tops row 0: ...`). None stated:
    /// the thing's boxes are what is known of its tops.
    pub fn all(entry: &Value) -> Result<Vec<Top>, String> {
        let Some(g) = entry.get("geometry") else {
            return Ok(Vec::new());
        };
        let mut tops = Vec::new();
        for (k, t) in rows(g, "tops").iter().enumerate() {
            let what = |p: &str| format!("geometry.tops row {k}: {p}");
            let size = pair(t.get("size_mm"), &what("size_mm"))?;
            if size[0] <= 0 || size[1] <= 0 {
                return Err(what("size_mm is above 0 each way"));
            }
            let top = whole(t.get("top_mm"), &what("top_mm"))?;
            if top <= 0 {
                return Err(what("top_mm is above 0"));
            }
            tops.push(Top {
                top,
                size,
                at: match t.get("at_mm") {
                    None => [0, 0],
                    v => pair(v, &what("at_mm"))?,
                },
            });
        }
        Ok(tops)
    }
}

/// How a thing laid along a line is walked above the ground (#11070, `geometry.deck`): a bridge, a pier, a raised path.
/// The world gives it one floor along its line, plank by plank (`sim::decks`); without the word a thing laid along a line
/// is drawn and nothing more. Lengths are whole mm:
///
/// - `width_mm`: how wide it is walked where the thing has no width of its own;
/// - `rise_mm`: how much higher its middle lies than its ends, from bank to bank (0 when left out);
/// - `over_water_mm`, in its stead: it is level, so far over the water under it, and has a bank at its first end alone;
/// - `platform_mm`: with it, how long and wide a platform its other end has (none when left out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deck {
    pub width: i64,
    pub rise: i64,
    pub over_water: Option<i64>,
    pub platform: i64,
}

impl Deck {
    /// How wide a deck may be, mm: from what a body needs to walk on it.
    pub const WIDTH: std::ops::RangeInclusive<i64> = 600..=20_000;

    /// The deck `entry` states, none where it states none, or why it cannot be read.
    pub fn read(entry: &Value) -> Result<Option<Deck>, String> {
        let Some(d) = entry.get("geometry").and_then(|g| g.get("deck")) else {
            return Ok(None);
        };
        let keys = ["width_mm", "rise_mm", "over_water_mm", "platform_mm"];
        let Some(stated) = d.obj() else {
            return Err("geometry.deck is an object".to_owned());
        };
        if let Some((k, _)) = stated.iter().find(|(k, _)| !keys.contains(&k.as_str())) {
            return Err(format!("geometry.deck.{k} is none of {}", keys.join(", ")));
        }
        let read = |key: &str, within: std::ops::RangeInclusive<i64>| {
            let what = format!("geometry.deck.{key}");
            let v = d.get(key).map(|v| whole(Some(v), &what)).transpose()?;
            match v.filter(|v| !within.contains(v)) {
                Some(_) => Err(format!(
                    "{what} is {} to {} mm",
                    within.start(),
                    within.end()
                )),
                None => Ok(v),
            }
        };
        let width = read("width_mm", Deck::WIDTH)?.ok_or("geometry.deck states width_mm")?;
        let (rise, over_water) = (
            read("rise_mm", 0..=10_000)?,
            read("over_water_mm", 200..=10_000)?,
        );
        let platform = read("platform_mm", 1_000..=20_000)?;
        if rise.is_some() && over_water.is_some() {
            return Err("geometry.deck states rise_mm or over_water_mm, not both".to_owned());
        }
        if platform.is_some() && over_water.is_none() {
            return Err("geometry.deck states platform_mm only with over_water_mm".to_owned());
        }
        Ok(Some(Deck {
            width,
            rise: rise.unwrap_or(0),
            over_water,
            platform: platform.unwrap_or(0),
        }))
    }
}

/// How a thing laid along a line stands up from the ground and stops who comes to it (#11141, `geometry.border`): a hedge,
/// a fence, a wall round a garden. The world gives it boxes along its line (`sim::borders`), as thick and as high as its
/// kind says, whatever width its line was laid with. Lengths are whole mm: `thick_mm` and `high_mm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Border {
    pub thick: i64,
    pub high: i64,
}

impl Border {
    /// How thick one may be, mm.
    pub const THICK: std::ops::RangeInclusive<i64> = 50..=5_000;
    /// How high one may be, mm.
    pub const HIGH: std::ops::RangeInclusive<i64> = 50..=12_000;

    /// The border `entry` states, none where it states none, or why it cannot be read.
    pub fn read(entry: &Value) -> Result<Option<Border>, String> {
        let geometry = entry.get("geometry");
        let Some(b) = geometry.and_then(|g| g.get("border")) else {
            return Ok(None);
        };
        let Some(stated) = b.obj() else {
            return Err("geometry.border is an object".to_owned());
        };
        let keys = ["thick_mm", "high_mm"];
        if let Some((k, _)) = stated.iter().find(|(k, _)| !keys.contains(&k.as_str())) {
            return Err(format!(
                "geometry.border.{k} is none of {}",
                keys.join(", ")
            ));
        }
        if geometry.is_some_and(|g| g.get("deck").is_some()) {
            return Err("geometry states deck or border, not both".to_owned());
        }
        let read = |key: &str, within: std::ops::RangeInclusive<i64>| {
            let what = format!("geometry.border.{key}");
            match whole(b.get(key), &what)? {
                v if within.contains(&v) => Ok(v),
                _ => Err(format!(
                    "{what} is {} to {} mm",
                    within.start(),
                    within.end()
                )),
            }
        };
        Ok(Some(Border {
            thick: read("thick_mm", Border::THICK)?,
            high: read("high_mm", Border::HIGH)?,
        }))
    }
}

/// A thing that is a doorway by itself (#11141, `geometry.doorway`): a gate between its two posts. The word names the
/// state that says whether it stands open, a yes or no that begins as no (`"doorway": "open"`). One on the open ground
/// has a doorway of its own from the world (`worldd::gateways`), as wide as the thing: shut, it stops who comes, and
/// a body with hands walks through it, as through a house's door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gateway {
    /// The number of the state's field.
    pub opens: u64,
    /// How wide and how high it is, mm.
    pub width: i64,
    pub high: i64,
}

impl Gateway {
    /// How wide one may be, mm: from what a body walks through.
    pub const WIDTH: std::ops::RangeInclusive<i64> = 800..=20_000;

    /// The doorway `entry` states, none where it states none, or why it cannot be read.
    pub fn read(entry: &Value) -> Result<Option<Gateway>, String> {
        let geometry = entry.get("geometry");
        let Some(word) = geometry.and_then(|g| g.get("doorway")) else {
            return Ok(None);
        };
        let state = word.str().and_then(|s| entry.get("state")?.get(s));
        let yes_or_no = state.filter(|s| {
            s.get("type").and_then(Value::str) == Some("bool")
                && s.get("default") == Some(&Value::Bool(false))
        });
        let opens = match yes_or_no.and_then(|s| s.get("n")) {
            Some(Value::Int(n)) => u64::try_from(*n).ok(),
            _ => None,
        };
        let opens = opens
            .ok_or("geometry.doorway names a state of the thing, a yes or no that begins as no")?;
        if geometry.is_some_and(|g| g.get("deck").or(g.get("border")).is_some()) {
            return Err("geometry states doorway, or deck or border, not both".to_owned());
        }
        let bounds = geometry.and_then(|g| g.get("bounds_mm"));
        let side = |k: usize| {
            let of = bounds.and_then(Value::arr).and_then(|b| b.get(k));
            whole(of, "geometry.bounds_mm")
        };
        let (width, high) = (side(0)?, side(1)?);
        if !Gateway::WIDTH.contains(&width) {
            return Err(format!(
                "a thing with geometry.doorway is {} to {} mm wide",
                Gateway::WIDTH.start(),
                Gateway::WIDTH.end()
            ));
        }
        Ok(Some(Gateway { opens, width, high }))
    }
}

/// Everything an entry declares a thing is walked on and up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    pub floors: Vec<Floor>,
    pub stairs: Vec<Stair>,
    pub ladders: Vec<Ladder>,
}

/// The structural kind a declared floor is a node of (the import's `FLOOR`, `sim::ground::scene::FLOOR`): a kind whose
/// entry declares ways admits it as a child, a boot kind by the import and a creator's by its definition
/// ([`super::defined::read`]).
pub const FLOOR: &str = "eden:floor";

/// A standing body's height, mm (`sim::ground::BODY_HIGH`): a standing place's floor is at least this far above the
/// ground or the thing's floor under it, so nobody walks under a floor they cannot fit beneath.
pub const STANDING_HEIGHT_MM: i64 = 1_800;

const DEFAULT_WIDTH: i64 = 600;
const DEFAULT_RUN: i64 = 600;

/// A length of the ways, whole mm, at most [`super::defined::BOUNDS_MOST_MM`] either way (#6859): the most a thing's
/// bounds may be, so every sum the readers of the ways make (a floor's corners, a ladder's foot) stays in `i64`.
fn whole(v: Option<&Value>, what: &str) -> Result<i64, String> {
    let most = super::defined::BOUNDS_MOST_MM;
    match v {
        Some(Value::Int(n)) if n.unsigned_abs() <= u128::from(most.unsigned_abs()) => Ok(*n as i64),
        Some(Value::Int(_)) => Err(format!("{what} is over {most} mm either way")),
        _ => Err(format!("{what} is a whole number of mm")),
    }
}

fn pair(v: Option<&Value>, what: &str) -> Result<[i64; 2], String> {
    match v.and_then(Value::arr) {
        Some([a, b]) => Ok([whole(Some(a), what)?, whole(Some(b), what)?]),
        _ => Err(format!("{what} is [x, z] in whole mm")),
    }
}

fn rows<'a>(g: &'a Value, key: &str) -> &'a [Value] {
    g.get(key).and_then(Value::arr).unwrap_or(&[])
}

impl Ways {
    /// What `entry`'s geometry declares, or why it cannot be read (`geometry.floors row 0: ...`).
    pub fn read(entry: &Value) -> Result<Ways, String> {
        let Some(g) = entry.get("geometry") else {
            return Ok(Ways::default());
        };
        let mut w = Ways::default();
        for (k, f) in rows(g, "floors").iter().enumerate() {
            (w.floors).push(Floor::read(f, &format!("geometry.floors row {k}"))?);
        }
        // A standing place only where a body fits under it: its top this far above the ground (the thing's origin)
        // or above the highest of the thing's floors under it.
        for (k, f) in w.floors.iter().enumerate() {
            if !f.while_joined {
                continue;
            }
            let over = |o: &Floor| {
                (o.at[0] - f.at[0]).abs() * 2 < o.size[0] + f.size[0]
                    && (o.at[1] - f.at[1]).abs() * 2 < o.size[1] + f.size[1]
            };
            let below = w
                .floors
                .iter()
                .filter(|o| o.top < f.top && over(o))
                .map(|o| o.top)
                .max()
                .unwrap_or(0);
            if f.top - below < STANDING_HEIGHT_MM {
                return Err(format!(
                    "geometry.floors row {k}: a standing place (while_joined) is {} mm above what is under it; one is \
                     declared only {STANDING_HEIGHT_MM} mm or more up, so a body fits under it",
                    f.top - below
                ));
            }
        }
        for (k, s) in rows(g, "stairs").iter().enumerate() {
            let what = |p: &str| format!("geometry.stairs row {k}: {p}");
            let st = Stair {
                from: pair(s.get("from_mm"), &what("from_mm"))?,
                to: pair(s.get("to_mm"), &what("to_mm"))?,
                bottom: whole(s.get("bottom_mm"), &what("bottom_mm"))?,
                top: whole(s.get("top_mm"), &what("top_mm"))?,
                width: whole(s.get("width_mm"), &what("width_mm"))?,
            };
            if st.top <= st.bottom || st.width <= 0 || st.from == st.to {
                return Err(what("rises from bottom to top, over a run, with a width"));
            }
            w.stairs.push(st);
        }
        for (k, l) in rows(g, "ladders").iter().enumerate() {
            let what = |p: &str| format!("geometry.ladders row {k}: {p}");
            let face = match l.get("face").and_then(Value::str) {
                Some("front") => 1,
                Some("back") => -1,
                _ => return Err(what("face is \"front\" or \"back\"")),
            };
            let opt = |key: &str, d: i64| match l.get(key) {
                None => Ok(d),
                v => whole(v, &what(key)),
            };
            let holds = match l.get("holds_mm") {
                None => Vec::new(),
                Some(v) => v
                    .arr()
                    .unwrap_or(&[])
                    .iter()
                    .map(|p| match p.arr() {
                        Some([x, y, z]) => {
                            let mm = |v| whole(Some(v), &what("holds_mm"));
                            Ok([mm(x)?, mm(y)?, mm(z)?])
                        }
                        _ => Err(what(
                            "holds_mm is a list of holds, each [x, y, z] in whole mm",
                        )),
                    })
                    .collect::<Result<_, String>>()?,
            };
            let ld = Ladder {
                holds,
                face,
                at: opt("at_mm", 0)?,
                bottom: whole(l.get("bottom_mm"), &what("bottom_mm"))?,
                top: whole(l.get("top_mm"), &what("top_mm"))?,
                width: opt("width_mm", DEFAULT_WIDTH)?,
                run: opt("run_mm", DEFAULT_RUN)?,
            };
            if ld.top <= ld.bottom || ld.width <= 0 || ld.run <= 0 {
                return Err(what("rises from bottom to top, over a run, with a width"));
            }
            // Rung by rung from its bottom to its top: each a step's climb over the last at most, as a place's line of
            // holds. One over the top is for hands only.
            if l.get("holds_mm").is_some() {
                let most = super::defined::HOLD_STEP_MOST_MM;
                let step = |from: i64, to: i64| to > from && to - from <= most;
                let mut below = ld.bottom;
                let rises = ld.holds.iter().all(|h| {
                    let ok = step(below, h[1]);
                    below = h[1];
                    ok
                });
                let last = ld.holds.iter().rfind(|h| h[1] <= ld.top);
                if !rises || last.is_none_or(|h| ld.top - h[1] > most) {
                    return Err(what(&format!(
                        "holds_mm rises from bottom_mm to top_mm, each hold at most {most} mm over the one below"
                    )));
                }
            }
            w.ladders.push(ld);
        }
        // Those that stand only while its state says so come last (#11564): a floor each, whether it stands or not.
        for of in super::follows::read(entry)? {
            w.floors.extend(of.floors);
        }
        Ok(w)
    }

    /// Which floor a stair or ladder that ends at `at`, `y` mm up, ends on: of those at its height the nearest.
    pub fn floor_at(&self, y: i64, at: [i64; 2]) -> Option<usize> {
        let far = |f: &Floor| {
            let d = |a: i64, c: i64, h: i64| a.saturating_sub(c).saturating_abs().saturating_sub(h);
            d(at[0], f.at[0], f.size[0] / 2).max(d(at[1], f.at[1], f.size[1] / 2))
        };
        (0..self.floors.len())
            .filter(|k| self.floors[*k].top == y)
            .min_by_key(|k| far(&self.floors[*k]))
    }

    pub fn is_empty(&self) -> bool {
        self.floors.is_empty() && self.stairs.is_empty() && self.ladders.is_empty()
    }

    /// Section 7's keys 4 (floors), 5 (stairs) and 6 (ladders) as diagnostic notation, each a list of whole-mm rows:
    /// a floor `[top, x size, z size, x, z, while joined]`, a stair `[x0, z0, x1, z1, bottom, top, width]`, a ladder
    /// `[face, x, bottom, top, width, run]`, with its holds' points `x, y, z` in turn after when it gives any. None for
    /// a key with no rows.
    pub fn diag(&self) -> [Option<String>; 3] {
        let list = |r: Vec<Vec<i64>>| {
            (!r.is_empty()).then(|| {
                let rows: Vec<String> = r
                    .iter()
                    .map(|x| {
                        let n: Vec<String> = x.iter().map(i64::to_string).collect();
                        format!("[{}]", n.join(", "))
                    })
                    .collect();
                format!("[{}]", rows.join(", "))
            })
        };
        [
            list(
                self.floors
                    .iter()
                    .map(|f| {
                        vec![
                            f.top,
                            f.size[0],
                            f.size[1],
                            f.at[0],
                            f.at[1],
                            i64::from(f.while_joined),
                        ]
                    })
                    .collect(),
            ),
            list(
                self.stairs
                    .iter()
                    .map(|s| {
                        vec![
                            s.from[0], s.from[1], s.to[0], s.to[1], s.bottom, s.top, s.width,
                        ]
                    })
                    .collect(),
            ),
            list(
                self.ladders
                    .iter()
                    .map(|l| {
                        let row = [l.face, l.at, l.bottom, l.top, l.width, l.run];
                        row.into_iter()
                            .chain(l.holds.iter().flatten().copied())
                            .collect()
                    })
                    .collect(),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json::parse;

    #[test]
    fn a_frames_standing_places_and_ladders_read_and_number() {
        let e = parse(
            r#"{"geometry": {"bounds_mm": [1219, 3658, 76],
                "floors": [{"top_mm": 1800, "size_mm": [1144, 700], "at_mm": [0, -388], "while_joined": true}],
                "ladders": [{"face": "back", "bottom_mm": 0, "top_mm": 1800}]}}"#,
        )
        .unwrap();
        let w = Ways::read(&e).unwrap();
        assert!(w.floors[0].while_joined);
        assert_eq!(w.ladders[0].path(38), [[0, -638], [0, -38]]);
        let [f, s, l] = w.diag();
        assert_eq!(f.as_deref(), Some("[[1800, 1144, 700, 0, -388, 1]]"));
        assert_eq!(s, None);
        assert_eq!(l.as_deref(), Some("[[-1, 0, 0, 1800, 600, 600]]"));
    }

    #[test]
    fn a_standing_place_a_body_cannot_walk_under_is_refused() {
        let e = parse(
            r#"{"geometry": {"floors": [{"top_mm": 500, "size_mm": [1144, 900], "while_joined": true}]}}"#,
        )
        .unwrap();
        let why = Ways::read(&e).unwrap_err();
        assert!(why.contains("1800 mm or more up"), "{why}");
    }

    /// #10175: a top is read as a floor is, its middle the thing's when it names none; one that cannot be read is refused
    /// by its row. It is no way: a thing with tops is walked on no more than one without.
    #[test]
    fn a_things_tops_read_and_a_bad_one_is_refused_by_its_row() {
        let tops = |rows: &str| {
            let e = parse(&format!(r#"{{"geometry": {{"tops": {rows}}}}}"#)).unwrap();
            assert!(Ways::read(&e).unwrap().is_empty());
            Top::all(&e)
        };
        let desk = Top {
            top: 760,
            size: [1300, 600],
            at: [0, 0],
        };
        assert_eq!(
            tops(
                r#"[{"top_mm": 760, "size_mm": [1300, 600]},
                {"top_mm": 1000, "size_mm": [300, 200], "at_mm": [-400, 90]}]"#
            ),
            Ok(vec![
                desk,
                Top {
                    top: 1000,
                    size: [300, 200],
                    at: [-400, 90],
                }
            ])
        );
        assert_eq!(Top::all(&parse("{}").unwrap()), Ok(Vec::new()));
        for (bad, why) in [
            (
                r#"[{"size_mm": [10, 10]}]"#,
                "top_mm is a whole number of mm",
            ),
            (
                r#"[{"top_mm": 0, "size_mm": [10, 10]}]"#,
                "top_mm is above 0",
            ),
            (r#"[{"top_mm": 5}]"#, "size_mm is [x, z] in whole mm"),
            (
                r#"[{"top_mm": 5, "size_mm": [10, 0]}]"#,
                "size_mm is above 0 each way",
            ),
            (
                r#"[{"top_mm": 5, "size_mm": [10, 10], "at_mm": [1]}]"#,
                "at_mm is [x, z] in whole mm",
            ),
        ] {
            assert_eq!(
                tops(bad),
                Err(format!("geometry.tops row 0: {why}")),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_stair_that_does_not_rise_is_refused_by_its_row() {
        let e = parse(
            r#"{"geometry": {"stairs": [{"from_mm": [0, 0], "to_mm": [1000, 0], "bottom_mm": 500, "top_mm": 500, "width_mm": 900}]}}"#,
        )
        .unwrap();
        let why = Ways::read(&e).unwrap_err();
        assert!(why.starts_with("geometry.stairs row 0"), "{why}");
    }

    /// #5563: a ladder's rungs are read as it gives them, and join its numbers only then; ones that do not go up it rung
    /// by rung are refused.
    #[test]
    fn a_ladder_gives_its_rungs_foot_to_top() {
        let ways = |holds: &str| {
            Ways::read(
                &parse(&format!(
                    r#"{{"geometry": {{"bounds_mm": [600, 2000, 40],
                        "ladders": [{{"face": "front", "bottom_mm": 0, "top_mm": 1200, "holds_mm": {holds}}}]}}}}"#
                ))
                .unwrap(),
            )
        };
        let w = ways("[[0, 400, 20], [0, 800, 20], [0, 1300, 20]]").unwrap();
        assert_eq!(
            w.ladders[0].holds[2],
            [0, 1300, 20],
            "one over its top, for hands"
        );
        assert_eq!(
            w.diag()[2].as_deref(),
            Some("[[1, 0, 0, 1200, 600, 600, 0, 400, 20, 0, 800, 20, 0, 1300, 20]]")
        );
        for bad in [
            "[]",
            "[[0, 400]]",
            "[[0, 400, 20], [0, 400, 20], [0, 800, 20]]",
            "[[0, 500, 20]]",
            "[[0, 700, 20], [0, 1100, 20]]",
        ] {
            let why = ways(bad).unwrap_err();
            assert!(
                why.contains("geometry.ladders row 0: holds_mm"),
                "{bad}: {why}"
            );
        }
    }
}
