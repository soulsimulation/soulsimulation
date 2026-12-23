//! Where a load's crew stands (an entry's `crew` section, 26, #9006): published beside the kind's meaning, so a Soul's
//! client stands a part's carriers and holders, and stops a crew to put it in a place, where the world's own rows do,
//! from the world's facts and not from copies of numbers. The world judges every step as before (a crew's step only
//! clear of every body, #8406); these are where such steps are known to work.
//!
//! - `carry_mm`: where its two carriers stand to carry it, the back's then the front's, each a point in its own frame
//!   (x across, z along its length, y 0 at the ground under it). Taken from a place it is seated in, they stand as far
//!   along it, `put_off_mm` off its line, outside what it is seated in.
//! - `put_off_mm`: how far outside the line of a place it goes into its crew stops to put it in or take it out, across
//!   that line along the place's own axis, so carriers stand a body's room off where it goes.
//! - `hold_mm`: where its two holders stand to hold it standing, the left's then the right's, in its own frame (x along
//!   its width, z off its plane), each within a grip's reach (0.7 m) of the hands at its edge. A holder stands |z| off
//!   the plane on the side away from what the part is seated in (the side its middle lies from that thing's origin;
//!   within 1 mm of level with it, +z); with the part seated in nothing, on the side its z says (#9091). A Soul's
//!   client does the same (#9114), for a standard body: it is not told its body's size.
//!
//! The world's own build stands its crews there too (#9070, `worldd`'s `steps::stations`), and its holding stance
//! keeps a seated part's holders there (#9091, `sim`'s `grips::stance_said`), so the section is the one source for
//! where a crew stands; it replaces the state fields `member_stand_mm` and `member_across_mm`.
//!
//! Beside the meaning (sections 20 and up), the section is in no kind's hash: a world serving an entry that gained it
//! keeps its kind's pin.

use crate::kinds::defined::BOUNDS_MOST_MM;
use crate::rules::json::Value as Json;

/// The section's keys.
pub const KEYS: [&str; 3] = ["carry_mm", "put_off_mm", "hold_mm"];

/// What `carry_mm` and `hold_mm` must be, in the words both checks give.
const PLACES: &str =
    "two different places, each [x, y, z] in whole millimetres from -1000000 to 1000000";
/// What `put_off_mm` must be, in the words both checks give.
const OFF: &str = "whole millimetres from 1 to 1000000";

/// A whole number, as an `i64`.
fn mm(v: &Json) -> Option<i64> {
    match v {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    }
}

/// What a load's entry says of its crew: each part as written, or none when the entry does not say it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Crew {
    /// The back carrier's and the front carrier's places, mm in the load's own frame.
    pub carry_mm: Option<[[i64; 3]; 2]>,
    /// How far outside a place's line its crew stops to put it in, mm.
    pub put_off_mm: Option<i64>,
    /// The left holder's and the right holder's places, mm in the load's own frame.
    pub hold_mm: Option<[[i64; 3]; 2]>,
}

impl Crew {
    /// The `crew` section of `entry`, checked: none when there is no section; refused naming the path at fault when
    /// it is not an object of [`KEYS`] saying at least one, two points of three whole millimetres for `carry_mm` and
    /// `hold_mm` (two different places), and whole millimetres above zero for `put_off_mm`, every number within
    /// [`BOUNDS_MOST_MM`] of zero as a kind's bounds are (#9070). `tools/entry/format.mjs` checks the same, in the
    /// same words.
    pub fn read(entry: &Json) -> Result<Option<Crew>, String> {
        let Some(c) = entry.get("crew") else {
            return Ok(None);
        };
        let Some(o) = c.obj() else {
            return Err("crew: an object of carry_mm, put_off_mm and hold_mm".into());
        };
        if let Some((k, _)) = o.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
            return Err(format!(
                "crew.{k}: unknown key; expected {}",
                KEYS.join(", ")
            ));
        }
        let pair = |key: &str| -> Result<Option<[[i64; 3]; 2]>, String> {
            let Some(v) = c.get(key) else {
                return Ok(None);
            };
            let point = |p: &Json| -> Option<[i64; 3]> {
                let mm =
                    |v: &Json| mm(v).filter(|n| n.unsigned_abs() <= BOUNDS_MOST_MM.unsigned_abs());
                match p.arr()? {
                    [x, y, z] => Some([mm(x)?, mm(y)?, mm(z)?]),
                    _ => None,
                }
            };
            match v.arr() {
                Some([a, b]) => match (point(a), point(b)) {
                    (Some(a), Some(b)) if a != b => Ok(Some([a, b])),
                    _ => Err(format!("crew.{key}: {PLACES}")),
                },
                _ => Err(format!("crew.{key}: {PLACES}")),
            }
        };
        let put_off_mm = match c.get("put_off_mm") {
            None => None,
            Some(v) => match mm(v).filter(|n| (1..=BOUNDS_MOST_MM).contains(n)) {
                Some(n) => Some(n),
                None => return Err(format!("crew.put_off_mm: {OFF}")),
            },
        };
        let crew = Crew {
            carry_mm: pair("carry_mm")?,
            put_off_mm,
            hold_mm: pair("hold_mm")?,
        };
        if crew == Crew::default() {
            return Err("crew: says at least one of carry_mm, put_off_mm and hold_mm".into());
        }
        Ok(Some(crew))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json::parse;

    fn read(text: &str) -> Result<Option<Crew>, String> {
        Crew::read(&parse(text).expect("JSON"))
    }

    #[test]
    fn i9006_a_crew_section_is_read_and_a_wrong_one_named() {
        assert_eq!(read(r#"{"kind": "t:beam"}"#), Ok(None));
        assert_eq!(
            read(
                r#"{"crew": {"carry_mm": [[0, 0, -760], [0, 0, 760]], "put_off_mm": 450,
                    "hold_mm": [[-1600, 0, 500], [1600, 0, 500]]}}"#
            ),
            Ok(Some(Crew {
                carry_mm: Some([[0, 0, -760], [0, 0, 760]]),
                put_off_mm: Some(450),
                hold_mm: Some([[-1600, 0, 500], [1600, 0, 500]]),
            }))
        );
        assert_eq!(
            read(r#"{"crew": {"put_off_mm": 450}}"#),
            Ok(Some(Crew {
                put_off_mm: Some(450),
                ..Crew::default()
            }))
        );
        for (text, path) in [
            (r#"{"crew": []}"#, "crew:"),
            (r#"{"crew": {}}"#, "crew:"),
            (r#"{"crew": {"stop_mm": 450}}"#, "crew.stop_mm:"),
            (r#"{"crew": {"put_off_mm": 0}}"#, "crew.put_off_mm:"),
            (r#"{"crew": {"carry_mm": [[0, 0, 760]]}}"#, "crew.carry_mm:"),
            (
                r#"{"crew": {"carry_mm": [[0, 0, 760], [0, 0, 760]]}}"#,
                "crew.carry_mm:",
            ),
            (
                r#"{"crew": {"hold_mm": [[0, 0], [1, 0, 0]]}}"#,
                "crew.hold_mm:",
            ),
            // #9070: every number within a kind's bounds' limit.
            (
                r#"{"crew": {"carry_mm": [[0, 0, -1000001], [0, 0, 760]]}}"#,
                "crew.carry_mm:",
            ),
            (r#"{"crew": {"put_off_mm": 1000001}}"#, "crew.put_off_mm:"),
            (r#"{"crew": {"put_off_mm": 450.5}}"#, "crew.put_off_mm:"),
        ] {
            let e = read(text).expect_err(text);
            assert!(e.starts_with(path), "{text}: {e}");
        }
        // The least whole number there is, whose size no i64 holds, is refused as any other past the bound.
        let least = format!(
            r#"{{"crew": {{"hold_mm": [[{}, 0, 0], [1, 0, 0]]}}}}"#,
            i64::MIN
        );
        assert!(read(&least).unwrap_err().starts_with("crew.hold_mm:"));
        assert_eq!(
            read(r#"{"crew": {"carry_mm": [[0, 0, -1000000], [0, 0, 1000000]], "put_off_mm": 1000000}}"#)
                .map(|c| c.map(|c| c.put_off_mm)),
            Ok(Some(Some(1_000_000))),
            "the limit itself"
        );
    }
}
