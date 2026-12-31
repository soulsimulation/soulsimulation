//! A world's own mood: the colours and strengths a creator gives its sky, its moon, stars and northern lights, its light,
//! its haze and its ground, as numbers and not as one of a list of names. Three fields, each written by a creator's edit, logged and streamed as any set is,
//! and undone like any other. Display only: no rule reads them, and the world's clock runs on.
//!
//! - [`F_MOOD`], on the world's own node: rows `[name, number]`, the names those of [`PARTS`].
//! - [`F_GROUND_COLOURS`], on the open ground for the whole of it, or on a place on it with an outline for that area alone:
//!   rows `[name, rgb]`, the names those of [`GROUND`]. It stands beside the ground's palette
//!   (`ground_palette::F_GROUND_PALETTE`), which says what the ground is made of; this says what colour that has.
//! - [`F_FOG`], on the world's own node: `[level, end]`, the fog of a creator's weather, 0 to 100, and the world time that
//!   weather ends at. It is in force while the weather's next change is that end (`sky::F_WEATHER_NEXT`), so it goes with
//!   the weather it was set with. A later weather with that same end says its own fog, or that it has none
//!   (`edit.weather-partial` in `sim`).
//!
//! A name that is not there is the page's own, and the empty list is none at all, which an undo of the first set writes
//! (`edit::claims::neutral`, `sky::unset_on_world`). A colour is a whole number from 0 to 0xffffff. So that a world stays
//! readable, what lies behind a Soul is never black: a colour's brightest channel is at least its part's floor.
//! Anything else is refused [`MALFORMED`], with the words that say what would be right.

use crate::encode::Value;
use crate::sky::as_int;
use crate::tint::RGB_MOST;

/// The mood of the whole world, on its own node.
pub const F_MOOD: u64 = 176;
/// The ground's own colours, on the open ground or on a place that lies on it.
pub const F_GROUND_COLOURS: u64 = 177;
/// The fog of a creator's weather, on the world's own node.
pub const F_FOG: u64 = 178;
/// A mood, a ground's colours or a fog that does not read as one, or on a node that has none.
pub const MALFORMED: &str = "edit.mood-malformed";

/// What a row's number is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    /// A colour whose brightest channel is at least this.
    Colour(u64),
    /// A whole number from the first to the second, and what it counts.
    From(u64, u64, &'static str),
}

/// The mood's parts.
pub const PARTS: [(&str, Is); 15] = [
    ("mood:zenith", Is::Colour(0)),
    ("mood:horizon", Is::Colour(0x20)),
    ("mood:sun", Is::Colour(0x60)),
    (
        "mood:sun-strength",
        Is::From(30, 150, "percent of the page's own"),
    ),
    ("mood:light", Is::Colour(0x60)),
    (
        "mood:light-strength",
        Is::From(50, 150, "percent of the page's own"),
    ),
    ("mood:haze", Is::Colour(0x20)),
    ("mood:sight", Is::From(100, 2000, "metres")),
    ("mood:moon", Is::Colour(0x40)),
    (
        "mood:moon-size",
        Is::From(50, 1500, "percent of the page's own"),
    ),
    // Its phase. Not said, it is the date's.
    (
        "mood:moon-lit",
        Is::From(0, 100, "percent of its face, 100 a full moon"),
    ),
    ("mood:stars", Is::From(0, 300, "percent of the page's own")),
    // The northern lights: their colour low in the sky, the one they fade into above it, and how strong they are.
    ("mood:aurora", Is::Colour(0x40)),
    ("mood:aurora-top", Is::Colour(0x40)),
    (
        "mood:aurora-strength",
        Is::From(
            0,
            200,
            "percent of the page's own, over 100 also faint by day",
        ),
    ),
];
/// The ground's four colours.
pub const GROUND: [(&str, Is); 4] = [
    ("ground:low", Is::Colour(0x18)),
    ("ground:base", Is::Colour(0x18)),
    ("ground:high", Is::Colour(0x18)),
    ("ground:rock", Is::Colour(0x18)),
];

/// Whether `field` is one of this module's, which are set whole: never in rows, never by a link.
pub fn whole(field: u64) -> bool {
    [F_MOOD, F_GROUND_COLOURS, F_FOG].contains(&field)
}

/// The words for a row or a link's row into one of them.
pub const SET_WHOLE: &str = "a mood, a ground's colours and a fog are set whole, never in rows";

/// The rows of `v`, each a name of `parts` with its number, each name at most once; or why it does not read as that.
fn rows(v: &Value, parts: &[(&str, Is)]) -> Result<(), String> {
    let names = || {
        let all: Vec<&str> = parts.iter().map(|(n, _)| *n).collect();
        all.join(", ")
    };
    let Value::Array(rows) = v else {
        return Err(format!("a list of [name, number], the names {}", names()));
    };
    let mut seen: Vec<&str> = Vec::with_capacity(rows.len().min(parts.len()));
    for r in rows {
        let pair = match r {
            Value::Array(r) => match r.as_slice() {
                [Value::Text(n), Value::Uint(x)] => Some((n.as_str(), *x)),
                _ => None,
            },
            _ => None,
        };
        let Some((name, x)) = pair else {
            return Err("a row is [name, whole number]".to_owned());
        };
        let Some((name, is)) = parts.iter().find(|(n, _)| *n == name) else {
            return Err(format!("{name} is none of {}", names()));
        };
        if seen.contains(name) {
            return Err(format!("{name} is said twice"));
        }
        seen.push(name);
        match *is {
            Is::Colour(_) if x > RGB_MOST => {
                return Err(format!("{name} is a colour, 0 to 0xffffff, not {x}"));
            }
            Is::Colour(floor) if brightest(x) < floor => {
                return Err(format!(
                    "{name} #{x:06x} is too dark to see anything by: its brightest channel is at least {floor:02x}"
                ));
            }
            Is::From(least, most, of) if !(least..=most).contains(&x) => {
                return Err(format!("{name} is {least} to {most} {of}, not {x}"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// A colour's brightest channel, 0 to 255.
fn brightest(rgb: u64) -> u64 {
    (rgb >> 16 & 0xff).max(rgb >> 8 & 0xff).max(rgb & 0xff)
}

/// A fog's level and end, as `v` holds them.
pub fn fog(v: &Value) -> Option<(i64, i64)> {
    match v {
        Value::Array(f) => match f.as_slice() {
            [level, end] => Some((as_int(level)?, as_int(end)?)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `to` may be written to `field` of a node of `kind`: any write to another field may. `root` whether the node is
/// the world's own, `outlined` whether it lies on the open ground and has an outline (a room has one in its own frame, and
/// no ground). Otherwise the refusal's words.
pub fn check(
    field: u64,
    kind: &str,
    root: bool,
    outlined: impl FnOnce() -> bool,
    to: &Value,
) -> Result<(), String> {
    match field {
        F_MOOD | F_FOG if !root => {
            Err("a mood and a weather's fog are the whole world's, set on its own node".to_owned())
        }
        F_MOOD => rows(to, &PARTS),
        F_FOG => match fog(to) {
            Some((0..=100, _)) => Ok(()),
            _ if *to == Value::Array(Vec::new()) => Ok(()),
            _ => Err("a fog is [0 to 100, the world time its weather ends at]".to_owned()),
        },
        F_GROUND_COLOURS if crate::arrival::is_ground(kind) || outlined() => rows(to, &GROUND),
        F_GROUND_COLOURS => Err(format!(
            "the ground's colours are set on the open ground or on a place with an outline that lies on it, not on {}",
            crate::world_model::plain(kind)
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::Name;

    fn list(rows: &[(&str, u64)]) -> Value {
        let row = |&(n, x): &(&str, u64)| {
            Value::Array(vec![Value::Text(Name::new(n).unwrap()), Value::Uint(x)])
        };
        Value::Array(rows.iter().map(row).collect())
    }

    fn mood(to: &Value) -> Result<(), String> {
        check(F_MOOD, "souls:world", true, || false, to)
    }

    #[test]
    fn a_mood_is_any_of_its_parts_each_once_within_its_limits() {
        for ok in [
            list(&[]),
            list(&[("mood:zenith", 0)]),
            list(&[("mood:sight", 100), ("mood:haze", 0xff_b0c0)]),
            list(&[("mood:sun-strength", 30), ("mood:light-strength", 150)]),
            list(&[("mood:moon", 0xf4_efe2), ("mood:moon-size", 1500)]),
            list(&[("mood:moon-size", 50), ("mood:stars", 0)]),
            list(&[("mood:moon-lit", 0)]),
            list(&[("mood:moon-size", 1500), ("mood:moon-lit", 100)]),
            list(&[("mood:aurora", 0x39_ff9c), ("mood:aurora-strength", 200)]),
            list(&[("mood:aurora-top", 0x40), ("mood:aurora-strength", 0)]),
            list(&PARTS.map(|(n, is)| match is {
                Is::Colour(_) => (n, RGB_MOST),
                Is::From(least, ..) => (n, least),
            })),
        ] {
            assert_eq!(mood(&ok), Ok(()), "{ok:?}");
        }
        for (bad, says) in [
            (list(&[("mood:sight", 99)]), "100 to 2000 metres, not 99"),
            (list(&[("mood:sun-strength", 151)]), "30 to 150"),
            (list(&[("mood:sun", 0x100_0000)]), "a colour"),
            (list(&[("mood:horizon", 0x1f_0000)]), "too dark"),
            (list(&[("mood:sun", 1), ("mood:sun", 1)]), "too dark"),
            (
                list(&[("mood:zenith", 1), ("mood:zenith", 1)]),
                "said twice",
            ),
            (list(&[("mood:comet", 1)]), "none of mood:zenith"),
            (list(&[("mood:moon", 0x3f_3f3f)]), "too dark"),
            (list(&[("mood:aurora", 0x3f_0000)]), "too dark"),
            (
                list(&[("mood:moon-size", 1501)]),
                "50 to 1500 percent of the page's own, not 1501",
            ),
            (list(&[("mood:moon-size", 6)]), "50 to 1500"),
            (
                list(&[("mood:moon-lit", 101)]),
                "0 to 100 percent of its face, 100 a full moon, not 101",
            ),
            (list(&[("mood:stars", 301)]), "0 to 300"),
            (list(&[("mood:aurora-strength", 201)]), "0 to 200"),
            (Value::Uint(3), "a list"),
            (Value::Array(vec![Value::Uint(3)]), "a row is"),
        ] {
            let why = mood(&bad).unwrap_err();
            assert!(why.contains(says), "{bad:?}: {why}");
        }
    }

    #[test]
    fn each_is_set_where_it_is_drawn_and_nowhere_else() {
        let red = list(&[("ground:base", 0x9c_3b22)]);
        let ground = |kind, outlined| check(F_GROUND_COLOURS, kind, false, || outlined, &red);
        assert_eq!(ground("eden:ground@3", false), Ok(()));
        assert_eq!(ground("eden:garden", true), Ok(()), "a place's outline");
        assert!(ground("eden:bench", false).is_err());
        let black = list(&[("ground:base", 0x17_1717)]);
        assert!(check(F_GROUND_COLOURS, "eden:ground", false, || false, &black).is_err());

        let fog = |root, to: &Value| check(F_FOG, "souls:world", root, || false, to);
        let level = |x, end| Value::Array(vec![Value::Uint(x), Value::Uint(end)]);
        assert_eq!(fog(true, &level(40, 7)), Ok(()));
        assert_eq!(fog(true, &Value::Array(Vec::new())), Ok(()), "none");
        assert!(fog(true, &level(101, 7)).is_err());
        assert!(fog(true, &Value::Uint(40)).is_err());
        assert!(fog(false, &level(40, 7)).is_err(), "not the world's node");
        assert!(check(F_MOOD, "eden:ground", false, || true, &list(&[])).is_err());
        assert_eq!(
            check(F_FOG + 1, "eden:bench", false, || false, &Value::Uint(1)),
            Ok(()),
            "another field"
        );
    }
}
