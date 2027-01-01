//! What a kind's entry says of lying in a water (`in_water`, #12300; `docs/soul-actions/entry/shape.md`): a water lily, a
//! swan, a fish. A thing of it that is put into a water lies `under_mm` under the surface, never in the bed; on dry land it
//! stands as anything does. The world gives it that height (`worldd::afloat`), so nobody who places it works it out. A
//! boat says it by the ground it is driven over (`vehicle`) or by its look, and lies on the surface.

use crate::rules::json::Value as Json;

/// The section's name.
pub const SECTION: &str = "in_water";
/// The section's keys.
pub const KEYS: [&str; 1] = ["under_mm"];
/// The deepest under the surface a kind may lie, mm.
pub const DEEPEST_MM: i128 = 10_000;

/// How far under the surface things of `entry` lie, mm; none where it says nothing of water, or why it can't be read.
pub fn read(entry: &Json) -> Result<Option<i64>, String> {
    let Some(w) = entry.get(SECTION) else {
        return Ok(None);
    };
    let Some(said) = w.obj() else {
        return Err("in_water: an object, {\"under_mm\": <whole mm>}".into());
    };
    if let Some((k, _)) = said.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
        return Err(format!("in_water.{k}: unknown key; expected under_mm"));
    }
    if entry.get("owner").and_then(Json::str) != Some("thing") {
        return Err("owner: \"thing\", for one that lies in a water".into());
    }
    for other in ["vehicle", "ride", "roams", "building"] {
        if entry.get(other).is_some() {
            return Err(format!("in_water: not together with a {other} section"));
        }
    }
    match w.get("under_mm") {
        Some(Json::Int(n)) if (0..=DEEPEST_MM).contains(n) => Ok(i64::try_from(*n).ok()),
        _ => Err(format!(
            "in_water.under_mm: how far under the surface it lies, whole mm, 0 to {DEEPEST_MM}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json::parse;

    #[test]
    fn i12300_a_kind_says_how_far_under_the_surface_it_lies() {
        let of =
            |more: &str| read(&parse(&format!(r#"{{"owner":"thing"{more}}}"#)).expect("an entry"));
        assert_eq!(of(""), Ok(None));
        assert_eq!(of(r#","in_water":{"under_mm":0}"#), Ok(Some(0)));
        assert_eq!(of(r#","in_water":{"under_mm":140}"#), Ok(Some(140)));
        for (more, at) in [
            (r#","in_water":true"#, "in_water:"),
            (r#","in_water":{}"#, "in_water.under_mm:"),
            (r#","in_water":{"under_mm":-1}"#, "in_water.under_mm:"),
            (r#","in_water":{"under_mm":10001}"#, "in_water.under_mm:"),
            (
                r#","in_water":{"under_mm":1,"over_mm":2}"#,
                "in_water.over_mm:",
            ),
            (r#","in_water":{"under_mm":1},"vehicle":{}"#, "in_water:"),
        ] {
            let why = of(more).expect_err(more);
            assert!(why.starts_with(at), "{more}: {why}");
        }
    }
}
