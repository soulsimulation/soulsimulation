//! Which walk boxes and which flat floors of a thing stand while a state of it has a value (#11564, `geometry.while`): a
//! drawbridge's deck while it is down, a gate's bars while they are not lifted, a lid while it is shut.
//!
//! `[{"field": "down", "is": ["true"], "solids_mm": [...], "floors": [...]}]`: `field` is a state of the thing, `is` the
//! values it stands for, in the words the looks table uses for them ([`super::parts::words`]), and the rows are those of
//! `geometry.solids_mm` and `geometry.floors`. What `geometry` says beside them always stands, and `solids_mm` is said
//! there, an empty list for none.
//!
//! What stands now is written on the thing, in the fields every reader of the ground reads already: its boxes
//! ([`F_SOLIDS`]) and each such floor's surface ([`F_SURFACES`], an empty list while it doesn't stand). [`Now`] says what
//! those are; `worldd::follows` writes them in the entry that sets the state, so nothing else asks what a state means.

use super::defined;
use super::parts;
use super::solid::F_SOLIDS;
use super::ways::Floor;
use crate::encode::Value;
use crate::rules::json::Value as Json;
use std::collections::BTreeMap;

/// A floor's surfaces, `[[height, [[x, z], ...]], ...]` whole mm.
pub const F_SURFACES: u64 = crate::select::F_SURFACES;
/// A floor's number in its thing, from 1, as its thing's record lists them.
pub const F_LEVEL: u64 = 5;

/// How soon at the least a form that sets such a state starts itself again by timer, µs: the walkers get a new map each
/// time, in one line with everything that is set down.
pub const LEAST_US: i64 = 2_000_000;

/// The most rows a kind states.
const MOST: usize = 16;

/// A thing as it is made, its size in parts per million of its kind's.
const FULL: i64 = 1_000_000;

/// What stands while a state has one of some values.
#[derive(Clone, Debug, PartialEq)]
pub struct While {
    pub field: String,
    pub is: Vec<String>,
    /// Its boxes, as [`F_SOLIDS`] has rows.
    pub solids: Vec<Value>,
    pub floors: Vec<Floor>,
}

fn list<'a>(v: &'a Json, key: &str) -> Option<&'a [Json]> {
    v.get(key).map(|v| v.arr().unwrap_or(&[]))
}

/// What `entry` states, in its order; none where it states none, or why it can't be read (`geometry.while row 0: ...`).
pub fn read(entry: &Json) -> Result<Vec<While>, String> {
    let Some(g) = entry.get("geometry") else {
        return Ok(Vec::new());
    };
    let Some(stated) = g.get("while") else {
        return Ok(Vec::new());
    };
    let rows = stated.arr().filter(|r| !r.is_empty() && r.len() <= MOST);
    let rows = rows.ok_or_else(|| format!("geometry.while is a list of 1 to {MOST} rows"))?;
    rows.iter()
        .enumerate()
        .map(|(k, r)| one(entry, r, &format!("geometry.while row {k}")))
        .collect()
}

fn one(entry: &Json, r: &Json, row: &str) -> Result<While, String> {
    const KEYS: [&str; 4] = ["field", "is", "solids_mm", "floors"];
    let no = |why: String| Err(format!("{row}: {why}"));
    let Some(stated) = r.obj() else {
        return no("is an object".into());
    };
    if let Some((k, _)) = stated.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
        return no(format!("{k} is none of {}", KEYS.join(", ")));
    }
    let state = |f: &str| entry.get("state").and_then(|s| s.get(f)).cloned();
    let Some((field, of)) = r
        .get("field")
        .and_then(Json::str)
        .and_then(|f| Some((f, state(f)?)))
    else {
        return no("field names a state of the thing".into());
    };
    let of_type = of.get("type").and_then(Json::str);
    if !matches!(of_type, Some("bool" | "enum" | "int")) {
        return no(format!("the state {field} is a bool, an enum or an int"));
    }
    let is: Option<Vec<String>> = list(r, "is")
        .filter(|v| !v.is_empty())
        .and_then(|v| v.iter().map(|w| w.str().map(str::to_owned)).collect());
    let Some(is) = is else {
        return no(format!(
            "is lists the values of {field} it stands for, each in quotes, as the looks table names them (\"true\")"
        ));
    };
    let known = |w: &String| match of_type {
        Some("bool") => w == "true" || w == "false",
        Some("enum") => (of.get("values").and_then(Json::arr).unwrap_or(&[]).iter())
            .any(|v| parts::words(v).as_ref() == Some(w)),
        _ => w.parse::<i64>().is_ok_and(|n| n.to_string() == *w),
    };
    if let Some(w) = is.iter().find(|w| !known(w)) {
        return no(format!("{w} is no value of {field}"));
    }
    let solids = match r.get("solids_mm") {
        None => Vec::new(),
        Some(v) => match defined::solid_rows(v, &format!("{row}: solids_mm")) {
            Ok(Value::Array(rows)) => rows,
            Ok(_) => Vec::new(),
            Err((_, why)) => return Err(why),
        },
    };
    let floors = list(r, "floors").unwrap_or(&[]).iter().enumerate();
    let floors: Vec<Floor> = floors
        .map(|(k, f)| Floor::read(f, &format!("{row}: floors row {k}")))
        .collect::<Result<_, _>>()?;
    if floors.iter().any(|f| f.while_joined) {
        return no("a floor of a state is not while_joined".into());
    }
    if solids.is_empty() && floors.is_empty() {
        return no("states solids_mm or floors".into());
    }
    Ok(While {
        field: field.to_owned(),
        is,
        solids,
        floors,
    })
}

/// Why a record that states `geometry.while` can't have it: what it says beside it, or what it is. A thing whose place or
/// shape is not its own to keep (one that is carried, driven or laid along a line), and one the world gives boxes, a
/// doorway or floors of another kind, has none.
pub fn fits(entry: &Json) -> Result<(), String> {
    let rows = read(entry)?;
    if rows.is_empty() {
        return Ok(());
    }
    let g = entry.get("geometry");
    let no = |why: &str| Err(format!("geometry.while: {why}"));
    if g.and_then(|g| g.get("solids_mm"))
        .is_none_or(|v| v.arr().is_none())
    {
        return no("geometry.solids_mm says what always stands beside it, [] when nothing does");
    }
    for word in ["deck", "border"] {
        if g.is_some_and(|g| g.get(word).is_some()) {
            return no(&format!(
                "not together with geometry.{word}, whose boxes and floors the world lays"
            ));
        }
    }
    for word in ["building", "roams", "vehicle", "ride"] {
        if entry.get(word).is_some() {
            return no(&format!("not together with a {word} section"));
        }
    }
    if entry.get("owner").and_then(Json::str) != Some("thing") {
        return no("only a thing has it");
    }
    // A stair or a ladder up to such a floor would lead into the air while it doesn't stand.
    let ways = super::ways::Ways::read(entry)?;
    let plain = ways.floors.len() - rows.iter().map(|w| w.floors.len()).sum::<usize>();
    let half = (g.and_then(|g| g.get("bounds_mm")).and_then(Json::arr))
        .and_then(|b| match b.get(2) {
            Some(Json::Int(d)) => i64::try_from(*d / 2).ok(),
            _ => None,
        })
        .unwrap_or(0);
    let stairs = ways.stairs.iter().map(|s| (s.top, s.to));
    let ladders = ways.ladders.iter().map(|l| (l.top, l.path(half)[1]));
    if (stairs.chain(ladders)).any(|(top, at)| ways.floor_at(top, at).is_some_and(|k| k >= plain)) {
        return no(
            "a stair or a ladder ends on a floor of a state; next: give it a landing in geometry.floors",
        );
    }
    if defined::carried_kind(entry) {
        return no(
            "not for a thing that can be carried: one with a take form, a carrying crew or a point whose role is grip \
             (a handle that stays where it is has the role contact)",
        );
    }
    if g.is_some_and(|g| g.get("doorway").is_some()) {
        return no(
            "not together with geometry.doorway, which lets people through by itself (one that lets only some through is \
             a doorway with a lock); next: leave one of the two out",
        );
    }
    Ok(())
}

/// Whether `entry` has anything that follows a state of the thing: the quick question.
pub fn any(entry: &Json) -> bool {
    entry
        .get("geometry")
        .is_some_and(|g| g.get("while").is_some())
}

/// The numbers of the state fields of `entry` that something follows.
pub fn fields(entry: &Json) -> Vec<u64> {
    let number = |w: &While| match entry.get("state")?.get(&w.field)?.get("n")? {
        Json::Int(n) => u64::try_from(*n).ok(),
        _ => None,
    };
    let mut out: Vec<u64> = (read(entry).unwrap_or_default().iter())
        .filter_map(number)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// What of a thing stands now.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    /// Its boxes, as [`F_SOLIDS`] holds them.
    pub solids: Value,
    /// The surfaces of each floor that follows a state, as [`F_SURFACES`] holds them, by the floor's [`F_LEVEL`].
    pub floors: BTreeMap<u64, Value>,
}

impl Now {
    /// What stands of a thing of `entry` whose state fields have the words `held` (none for one not set: its default), at
    /// `size`, parts per million of its kind's. None where nothing of it follows a state.
    pub fn of(entry: &Json, held: &dyn Fn(&str) -> Option<String>, size: i64) -> Option<Now> {
        if !any(entry) {
            return None;
        }
        let rows = read(entry).ok()?;
        let g = entry.get("geometry")?;
        let mut solids = match g.get("solids_mm") {
            Some(v) if v.arr().is_some_and(|r| !r.is_empty()) => {
                match defined::solid_rows(v, "geometry.solids_mm").ok()? {
                    Value::Array(rows) => rows,
                    _ => return None,
                }
            }
            _ => Vec::new(),
        };
        let mut level = g.get("floors").and_then(Json::arr).map_or(0, <[Json]>::len) as u64;
        let mut floors = BTreeMap::new();
        for w in &rows {
            let now = held(&w.field).or_else(|| parts::default_words(entry, &w.field));
            let stands = now.is_some_and(|n| w.is.contains(&n));
            if stands {
                solids.extend(w.solids.iter().cloned());
            }
            for f in &w.floors {
                level += 1;
                let surface = if stands { vec![surface(f)] } else { Vec::new() };
                floors.insert(level, at_size(F_SURFACES, &Value::Array(surface), size));
            }
        }
        Some(Now {
            solids: at_size(F_SOLIDS, &Value::Array(solids), size),
            floors,
        })
    }
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

/// A floor's surface as the import draws it: its height and its four corners.
fn surface(f: &Floor) -> Value {
    let ([hx, hz], [x, z]) = ([f.size[0] / 2, f.size[1] / 2], f.at);
    let ring = [
        [x - hx, z - hz],
        [x + hx, z - hz],
        [x + hx, z + hz],
        [x - hx, z + hz],
    ];
    let ring = ring.map(|p| Value::Array(p.map(int).to_vec()));
    Value::Array(vec![int(f.top), Value::Array(ring.to_vec())])
}

/// The rows `value` of [`F_SOLIDS`] or [`F_SURFACES`], as a kind's record has them, for a thing of `size`, parts per
/// million of its kind's, each length to the nearest mm. Never for rows read from a thing: those have its size already.
pub fn at_size(field: u64, value: &Value, size: i64) -> Value {
    if size == FULL {
        return value.clone();
    }
    let length = |v: &Value| {
        let n = match v {
            Value::Uint(n) => i128::from(*n),
            Value::Nint(n) => -1 - i128::from(*n),
            other => return other.clone(),
        };
        let (n, half) = (n * i128::from(size), i128::from(FULL) / 2);
        let to = (n.abs() + half) / i128::from(FULL) * n.signum();
        int(i64::try_from(to).unwrap_or(i64::MAX / 4))
    };
    let array = |v: &Value, f: &dyn Fn(usize, &Value) -> Value| match v {
        Value::Array(a) => Value::Array(a.iter().enumerate().map(|(k, v)| f(k, v)).collect()),
        other => other.clone(),
    };
    let all = |v: &Value| array(v, &|_, v| length(v));
    match field {
        F_SOLIDS => array(value, &|_, row| {
            // `[cx, cz, hx, hz, yaw, y0, y1, ...]`
            array(row, &|k, v| match k {
                0..=3 | 5 | 6 => length(v),
                _ => v.clone(),
            })
        }),
        F_SURFACES => array(value, &|_, row| {
            array(row, &|k, v| match k {
                0 => length(v),
                1 => array(v, &|_, p| all(p)),
                _ => v.clone(),
            })
        }),
        _ => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json::parse;

    fn bridge(more: &str, rows: &str) -> Json {
        parse(&format!(
            r#"{{"owner": "thing", "state": {{
                 "down": {{"n": 40, "type": "bool", "default": false}},
                 "bars": {{"n": 41, "type": "enum", "values": ["shut", "half", "up"], "default": "shut"}},
                 "words": {{"n": 42, "type": "text", "default": null}}}},
                 "geometry": {{"bounds_mm": [3000, 4000, 6000]{more}, "while": {rows}}}}}"#
        ))
        .unwrap()
    }

    const POST: &str = r#", "solids_mm": [[-1400, 0, 100, 100, 0, 0, 4000]],
        "floors": [{"top_mm": 0, "size_mm": [1000, 1000]}]"#;
    const ROWS: &str = r#"[
        {"field": "down", "is": ["false"], "solids_mm": [[0, -2900, 1300, 60, 0, 0, 3999]]},
        {"field": "down", "is": ["true"], "floors": [{"top_mm": 100, "size_mm": [2400, 5800]}]},
        {"field": "bars", "is": ["shut", "half"], "solids_mm": [[0, 2900, 1300, 60, 90000, 0, 2000]]}]"#;

    /// Its boxes and floors for the words of its state, a state not set being its default; the floors numbered after those
    /// that always stand; at another size every length and no turn.
    #[test]
    fn i11564_what_stands_is_what_the_state_says() {
        let e = bridge(POST, ROWS);
        assert_eq!(fits(&e), Ok(()));
        assert_eq!(fields(&e), [40, 41]);
        let now = |down: Option<&str>, bars: Option<&str>, size| {
            let held = |f: &str| if f == "down" { down } else { bars }.map(str::to_owned);
            Now::of(&e, &held, size).unwrap()
        };
        let boxes = |n: &Now| match &n.solids {
            Value::Array(r) => r.len(),
            _ => 0,
        };
        let none = Value::Array(Vec::new());
        let up = now(None, None, FULL);
        assert_eq!((boxes(&up), &up.floors[&2]), (3, &none));
        let down = now(Some("true"), Some("up"), FULL);
        assert_eq!(boxes(&down), 1, "the post alone");
        let ring = [[-1200, -2900], [1200, -2900], [1200, 2900], [-1200, 2900]];
        let ring = ring.map(|p| Value::Array(p.map(int).to_vec())).to_vec();
        let deck = Value::Array(vec![int(100), Value::Array(ring)]);
        assert_eq!(down.floors, BTreeMap::from([(2, Value::Array(vec![deck]))]));
        let half = now(None, Some("half"), FULL / 2);
        let Value::Array(rows) = &half.solids else {
            panic!()
        };
        let want = [
            [0, -1450, 650, 30, 0, 0, 2000],
            [0, 1450, 650, 30, 90000, 0, 1000],
        ];
        let want = want.map(|r| Value::Array(r.map(int).to_vec()));
        assert_eq!(rows[1..], want, "3999 is halved to the nearest mm");
        assert_eq!(
            Now::of(&parse(r#"{"geometry": {}}"#).unwrap(), &|_| None, FULL),
            None
        );
    }

    /// What can't be read, and what can't be together, is refused by its row and with what to write.
    #[test]
    fn i11564_a_record_that_makes_no_sense_is_refused_by_its_row() {
        let row = |r: &str| fits(&bridge(POST, &format!("[{r}]"))).unwrap_err();
        for (bad, why) in [
            (
                r#"{"field": "open", "is": ["true"]}"#,
                "row 0: field names a state",
            ),
            (
                r#"{"field": "words", "is": ["true"]}"#,
                "is a bool, an enum or an int",
            ),
            (r#"{"field": "down", "is": [true]}"#, "each in quotes"),
            (
                r#"{"field": "down", "is": ["yes"]}"#,
                "yes is no value of down",
            ),
            (
                r#"{"field": "bars", "is": ["open"]}"#,
                "open is no value of bars",
            ),
            (
                r#"{"field": "down", "is": ["true"]}"#,
                "states solids_mm or floors",
            ),
            (
                r#"{"field": "down", "is": ["true"], "solids": []}"#,
                "solids is none of",
            ),
            (
                r#"{"field": "down", "is": ["true"], "solids_mm": [[1, 2]]}"#,
                "row 0: solids_mm row 0 is seven values",
            ),
            (
                r#"{"field": "down", "is": ["true"], "floors": [{"top_mm": 1}]}"#,
                "row 0: floors row 0: size_mm",
            ),
        ] {
            let said = row(bad);
            assert!(said.contains(why), "{bad}: {said}");
        }
        assert!(
            fits(&bridge("", ROWS))
                .unwrap_err()
                .contains("[] when nothing does")
        );
        assert_eq!(fits(&bridge(r#", "solids_mm": []"#, ROWS)), Ok(()));
        let both = format!(r#"{POST}, "doorway": "down""#);
        assert!(
            fits(&bridge(&both, ROWS))
                .unwrap_err()
                .contains("leave one of the two out")
        );
        let deck = format!(r#"{POST}, "deck": {{"width_mm": 900}}"#);
        assert!(
            fits(&bridge(&deck, ROWS))
                .unwrap_err()
                .contains("geometry.deck")
        );
    }
}
