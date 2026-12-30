//! Where the hands go on a thing one plays (#12041): a `contact` point's `plays`, what a hand of whoever plays the thing
//! does there. The page draws by it and the world reads it nowhere, so a wrong one would only be seen by looking: a new
//! definition is told here. `tools/entry/format.mjs` checks the same.

use crate::rules::json::Value as Json;

/// What a hand does: the fingers on it from above, at strings, round it, flat on it, with a stick on it.
pub const PLAYS: [&str; 5] = ["press", "pluck", "hold", "strike", "beat"];
/// How high the shoulders of a standard body are over its feet, and over the place it sits in, mm.
const SHOULDERS_MM: [i128; 2] = [1340, 500];
/// How far from the middle between the shoulders a hand gets, and how much farther a stick in it, mm.
const PLAYS_WITHIN_MM: i128 = 750;
const STICK_MM: i128 = 250;

/// The three whole numbers of an `at_mm`; one beyond a thousand kilometres counts as that, so that its square is a number.
fn at(v: &Json) -> Option<[i128; 3]> {
    let row = v.get("at_mm")?.arr()?.iter().map(|n| match n {
        Json::Int(n) => Some((*n).clamp(-1_000_000_000, 1_000_000_000)),
        _ => None,
    });
    row.collect::<Option<Vec<_>>>()?.try_into().ok()
}

/// Each `plays` of `entry` is one of [`PLAYS`] on a `contact` point, of a kind whose player the page can tell (the link
/// `player` and the state `music`), and a hand gets there from a `stand` point or a `sit` slot, where it has one. Else
/// where it is wrong, and why.
pub fn checked(entry: &Json) -> Result<(), String> {
    let list = |section: &str| entry.get(section).and_then(Json::obj).unwrap_or(&[]);
    let says = |v: &Json, key: &str, word: &str| v.get(key).and_then(Json::str) == Some(word);
    let points = list("points");
    let stands = points.iter().filter(|(_, p)| says(p, "role", "stand"));
    let sits = list("slots")
        .iter()
        .filter(|(_, s)| says(s, "admits", "body") && says(s, "posture", "sit"));
    let from: Vec<(String, [i128; 3])> = stands
        .map(|s| ("stands at points", s, SHOULDERS_MM[0]))
        .chain(sits.map(|s| ("sits in slots", s, SHOULDERS_MM[1])))
        .filter_map(|(how, (name, v), up)| {
            let [x, y, z] = at(v)?;
            Some((format!("{how}.{name}"), [x, y + up, z]))
        })
        .collect();
    for (name, p) in points {
        let Some(plays) = p.get("plays") else {
            continue;
        };
        let word = plays.str().filter(|w| PLAYS.contains(w));
        let Some(word) = word.filter(|_| says(p, "role", "contact")) else {
            return Err(format!(
                "points.{name}.plays: on a contact point only, what a hand of whoever plays the thing does there: {}",
                PLAYS.join(", ")
            ));
        };
        let has = |section: &str, key: &str| {
            let v = entry.get(section).and_then(|s| s.get(key));
            v.is_some_and(|v| v.obj().is_some())
        };
        if !has("links", "player") || !has("state", "music") {
            return Err(format!(
                "points.{name}.plays: nobody is seen playing it: the page shows whoever the link \"player\" names while \
                 the state \"music\" is not \"silent\", and this kind has not both"
            ));
        }
        let Some(to) = at(p) else { continue };
        let most = PLAYS_WITHIN_MM + if word == "beat" { STICK_MM } else { 0 };
        let off = |f: &[i128; 3]| (0..3).map(|i| (to[i] - f[i]).pow(2)).sum::<i128>();
        if let Some((who, f)) = from.iter().min_by_key(|(_, f)| off(f))
            && off(f) > most * most
        {
            let mm = off(f).isqrt();
            return Err(format!(
                "points.{name}.at_mm: out of reach: {} mm from the shoulders of whoever {who}, the nearest place to play \
                 it from; a hand gets {most} mm",
                mm + i128::from(mm * mm < off(f))
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::kinds::defined::{read, read_new};

    /// The harp of the guide, whole (`docs/soul-actions/entry-format.md`; the entry check's side:
    /// `tools/entry/played.test.mjs`).
    fn harp() -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let guide =
            std::fs::read_to_string(root.join("docs/soul-actions/entry-format.md")).unwrap();
        let (_, from) = guide
            .split_once("A harp one stands at, whole:\n\n```json\n")
            .expect("the example");
        from.split_once("\n```").expect("its end").0.to_owned()
    }

    #[test]
    fn i12041_the_guides_harp_is_taken_and_what_no_hand_can_do_is_refused() {
        let harp = harp();
        read_new(harp.as_bytes(), &|_| false).expect("the harp as it stands");
        for (was, now, why) in [
            (
                r#""plays": "pluck""#,
                r#""plays": "strum""#,
                "points.strings.plays: on a contact point only",
            ),
            (
                r#""at_mm": [0, 0, 700]"#,
                r#""at_mm": [0, 0, 700], "plays": "pluck""#,
                "points.player.plays: on a contact point only",
            ),
            (
                "[0, 1150, 80]",
                "[0, 2300, 80]",
                "points.strings.at_mm: out of reach: 1143 mm from the shoulders of whoever stands at points.player",
            ),
            (
                r#""music": {"n""#,
                r#""tune": {"n""#,
                "nobody is seen playing it",
            ),
        ] {
            let bad = harp.replacen(was, now, 1);
            assert_ne!(bad, harp, "{was}");
            let entry = crate::rules::json::parse(&bad).unwrap();
            let said = super::checked(&entry).unwrap_err();
            assert!(said.contains(why), "{now}: {said}");
        }
        // a number past all counting is far, and nothing falls over it
        let beyond = harp.replacen("[0, 1150, 80]", &format!("[0, {}, 80]", i128::MAX), 1);
        let entry = crate::rules::json::parse(&beyond).unwrap();
        assert!(super::checked(&entry).unwrap_err().contains("out of reach"));
        // told to whoever defines it, by name; one a world holds is still read
        let far = harp.replacen("[0, 1150, 80]", "[0, 1150, -230]", 1);
        let (name, detail) = read_new(far.as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid");
        assert!(
            detail.starts_with("points.strings.at_mm: out of reach: 949"),
            "{detail}"
        );
        read(far.as_bytes(), &|_| false).expect("a stored record is read");
        // a stick reaches further
        let beaten = far.replacen(r#""plays": "pluck""#, r#""plays": "beat""#, 1);
        read_new(beaten.as_bytes(), &|_| false).expect("beaten from there");
    }
}
