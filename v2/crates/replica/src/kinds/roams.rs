//! A thing the world itself moves (an entry's `roams` section, 12, #10179): it wanders round where a creator puts it and
//! makes way for everybody. Checked as `tools/entry/format.mjs` checks it, in the same words.
//!
//! - `within_mm`: how far from there it goes.
//! - `speed_mm_s`: how fast it walks; `hurry_mm_s`: how fast it gets out of somebody's way (left out: twice as fast).
//! - `rest_us`: its shortest and its longest rest.
//! - `body`: the released body it is drawn with (left out: its own look).
//!
//! It has no box in the ground ([`crate::kinds::defined::solids_of`]) and nothing is put on it: it stands in nobody's way.

use crate::rules::json::Value as Json;

pub(super) const KEYS: [&str; 5] = ["within_mm", "speed_mm_s", "hurry_mm_s", "rest_us", "body"];
/// The least and the most each number may say.
const WITHIN: [i64; 2] = [1_000, 30_000];
const SPEED: [i64; 2] = [50, 1_200];
const HURRY: [i64; 2] = [50, 2_400];
const REST: [i64; 2] = [2_000_000, 120_000_000];
/// The longest side such a thing may have, mm: it walks where a grown body may, and is no wider.
const SIDE_MOST_MM: i64 = 1_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roams {
    pub within_mm: i64,
    pub speed_mm_s: i64,
    pub hurry_mm_s: i64,
    pub rest_us: [i64; 2],
    /// The longer of its two sides on the ground.
    pub side_mm: i64,
}

fn whole(v: &Json) -> Option<i64> {
    match v {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    }
}

fn numbers(v: Option<&Json>) -> Option<Vec<i64>> {
    v?.arr()?.iter().map(whole).collect()
}

impl Roams {
    /// The `roams` section of `entry`: none when it has none; refused naming the path at fault.
    pub fn read(entry: &Json) -> Result<Option<Roams>, String> {
        let Some(r) = entry.get("roams") else {
            return Ok(None);
        };
        if entry.get("owner").and_then(Json::str) != Some("thing") {
            return Err("roams: a thing wanders; a body goes where its Soul sends it".into());
        }
        let Some(says) = r.obj() else {
            return Err(format!("roams: an object of {}", KEYS.join(", ")));
        };
        if let Some((k, _)) = says.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
            let keys = KEYS.join(", ");
            return Err(format!("roams.{k}: not a key of roams ({keys})"));
        }
        let of = |k: &str, [least, most]: [i64; 2]| {
            let v = r.get(k).and_then(whole);
            v.filter(|v| (least..=most).contains(v))
                .ok_or_else(|| format!("roams.{k}: a whole number, {least} to {most}"))
        };
        let within_mm = of("within_mm", WITHIN)?;
        let speed_mm_s = of("speed_mm_s", SPEED)?;
        let hurry_mm_s = match r.get("hurry_mm_s") {
            Some(_) => of("hurry_mm_s", HURRY)?,
            None => 2 * speed_mm_s,
        };
        if hurry_mm_s < speed_mm_s {
            return Err("roams.hurry_mm_s: no slower than it walks".into());
        }
        let rest_us = numbers(r.get("rest_us"))
            .and_then(|v| <[i64; 2]>::try_from(v).ok())
            .filter(|[a, b]| REST[0] <= *a && a <= b && *b <= REST[1])
            .ok_or_else(|| {
                let [a, b] = REST;
                format!(
                    "roams.rest_us: its shortest and its longest rest, microseconds, {a} to {b}"
                )
            })?;
        // Its walk is laid out ten minutes at a time: the longest way there and back, and a rest, fit in half of that.
        if 4 * within_mm * 1_000_000 / speed_mm_s + rest_us[1] > 300_000_000 {
            let what = "twice across and back, and its longest rest, take more than five minutes";
            return Err(format!(
                "roams.speed_mm_s: too slow for how far it goes: {what}"
            ));
        }
        let word = |b: &str| {
            b.starts_with(|c: char| c.is_ascii_lowercase())
                && b.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        if r.get("body").is_some_and(|b| !b.str().is_some_and(word)) {
            return Err("roams.body: the name of a released body".into());
        }
        let geometry = entry.get("geometry");
        let side_mm = numbers(geometry.and_then(|g| g.get("bounds_mm")))
            .filter(|b| b.len() == 3 && b.iter().all(|v| *v > 0))
            .map(|b| i64::max(b[0], b[2]))
            .filter(|side| *side <= SIDE_MOST_MM)
            .ok_or_else(|| {
                let what = "a thing that wanders says how large it is, no longer or wider than";
                format!("geometry.bounds_mm: {what} {SIDE_MOST_MM} mm")
            })?;
        if geometry.is_some_and(|g| g.get("solids_mm").is_some()) {
            let what = "a thing that wanders stands in nobody's way: leave it out";
            return Err(format!("geometry.solids_mm: {what}"));
        }
        let none = ["slots", "children", "vehicle", "ride"];
        if let Some(k) = none.into_iter().find(|k| entry.get(k).is_some()) {
            let what = "a thing that wanders has none: nothing is put on it";
            return Err(format!("{k}: {what}"));
        }
        let how = entry.get("motion").and_then(|m| m.get("how"));
        if how.and_then(Json::str) != Some("fixed") {
            return Err("motion.how: fixed: nobody carries or pushes a thing that wanders".into());
        }
        Ok(Some(Roams {
            within_mm,
            speed_mm_s,
            hurry_mm_s,
            rest_us,
            side_mm,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json::parse;

    const ONE: &str = r#"{"owner":"thing","geometry":{"bounds_mm":[400,250,500]},"motion":{"how":"fixed"},"roams":{"within_mm":4000,"speed_mm_s":250,"rest_us":[3000000,9000000]}}"#;

    #[test]
    fn a_kind_that_wanders_says_how_far_how_fast_and_how_large() {
        let read = |t: &str| Roams::read(&parse(t).unwrap());
        assert_eq!(read(r#"{"owner":"thing"}"#), Ok(None));
        let is = Roams {
            within_mm: 4_000,
            speed_mm_s: 250,
            hurry_mm_s: 500,
            rest_us: [3_000_000, 9_000_000],
            side_mm: 500,
        };
        assert_eq!(read(ONE), Ok(Some(is)));
        let pace = "250,\"rest";
        let rest = "[3000000,9000000]";
        let size = "[400,250,500]";
        for (was, now, at) in [
            ("\"thing\"", "\"body\"", "roams"),
            ("4000", "400", "roams.within_mm"),
            (pace, "1300,\"rest", "roams.speed_mm_s"),
            (pace, "250,\"hurry_mm_s\":200,\"rest", "roams.hurry_mm_s"),
            (pace, "250,\"pace\":1,\"rest", "roams.pace"),
            (pace, "250,\"body\":\"A dog\",\"rest", "roams.body"),
            (rest, "[9000000,3000000]", "roams.rest_us"),
            (rest, "[3000000]", "roams.rest_us"),
            ("4000", "30000", "roams.speed_mm_s"),
            (size, "[400,250,1600]", "geometry.bounds_mm"),
            (size, "[400,250,500],\"solids_mm\":[]", "geometry.solids_mm"),
            ("\"motion\"", "\"slots\":{},\"motion\"", "slots"),
            ("\"fixed\"", "\"carried\"", "motion.how"),
        ] {
            assert!(ONE.contains(was), "{was}");
            let said = read(&ONE.replacen(was, now, 1)).expect_err(now);
            assert!(said.starts_with(&format!("{at}: ")), "{now}: {said}");
        }
    }

    #[test]
    fn it_has_no_box_in_the_ground() {
        use crate::kinds::defined::solids_of;
        assert_eq!(solids_of(&parse(ONE).unwrap()), None);
        let still = ONE.replace("\"roams\"", "\"was\"");
        assert!(solids_of(&parse(&still).unwrap()).is_some());
    }
}
