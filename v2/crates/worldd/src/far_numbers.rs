//! The numbers a command may name (#12300), judged in one place as it arrives, before anything reads them: a place
//! (a list of whole numbers, µm) lies within [`PLACE_MOST`] of the middle on each axis, far past the largest ground
//! there can be ([`replica::edit::reach::GROUND_MOST_MM`]), and any other whole number is within [`NUMBER_MOST`]
//! either way from 0, which every time in µs, amount, angle and distance is. So what the world works out from them
//! stays far from an integer's ends. What a log holds is read as it is.

use std::collections::BTreeMap;

use replica::effects::Refusal;
use replica::encode::Value;
use replica::intents::Intent;
use replica::kinds::defined;

/// The farthest a place a command names may lie from the middle on an axis, µm: 100 km.
pub const PLACE_MOST: u64 = defined::LENGTH_MOST_MM as u64 * 1_000;
/// The most any other whole number of a command is, either way from 0.
pub const NUMBER_MOST: u64 = defined::NUMBER_MOST as u64;

/// How far `v` is from 0, when it is a whole number.
fn size(v: &Value) -> Option<u64> {
    match v {
        Value::Uint(n) => Some(*n),
        Value::Nint(n) => Some(n.saturating_add(1)),
        _ => None,
    }
}

/// The most that `v`, or a number in it, is past; `places`: whether a list of whole numbers is a place.
fn past(v: &Value, places: bool) -> Option<u64> {
    match v {
        Value::Array(a) => {
            let place = places && a.iter().all(|v| size(v).is_some());
            let most = if place { PLACE_MOST } else { NUMBER_MOST };
            a.iter().find_map(|v| match size(v) {
                Some(n) => (n > most).then_some(most),
                None => past(v, places),
            })
        }
        Value::Map(m) => m.values().find_map(|v| past(v, places)),
        v => size(v).filter(|n| *n > NUMBER_MOST).map(|_| NUMBER_MOST),
    }
}

/// Refuses `intent` when a number in its parameters, or in those of an act it falls back to, is out of range. An edit
/// writes lists that are no places (an amount with the time it was set), so there each is a number.
pub fn within(intent: &Intent) -> Result<(), Refusal> {
    let places = intent.verb.as_str() != replica::edit::wire::VERB;
    let bad = |p: &BTreeMap<u64, Value>| p.iter().find_map(|(k, v)| Some((*k, past(v, places)?)));
    let all =
        std::iter::once(&intent.parameters).chain(intent.fallbacks.iter().map(|f| &f.parameters));
    match all.into_iter().find_map(bad) {
        None => Ok(()),
        Some((k, most)) => Err(Refusal {
            name: "intent.int-out-of-range",
            detail: match most {
                PLACE_MOST => format!(
                    "parameter {k}: a place lies from -{most} µm to {most} µm on each axis; next: name one in this world"
                ),
                _ => format!("parameter {k}: a whole number is from -{most} to {most}"),
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::effects::Actor;
    use replica::encode::Name;
    use replica::ids::{Id, Scope};
    use replica::intents::Fallback;
    use replica::rules::json::{self, Value as Json};

    const PLACE: i64 = PLACE_MOST as i64;
    const NUMBER: i64 = NUMBER_MOST as i64;

    fn n(v: i64) -> Value {
        u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
    }

    fn list(v: &[i64]) -> Value {
        Value::Array(v.iter().copied().map(n).collect())
    }

    fn sent(verb: &str, v: Value) -> Intent {
        Intent {
            actor: Actor::Soul(Id::new(Scope([1; 16]), 1).unwrap()),
            verb: Name::new(verb).unwrap(),
            target: None,
            parameters: BTreeMap::from([(1, v)]),
            sequence: 1,
            basis: Value::Uint(0),
            expiry: 1,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        }
    }

    fn taken(verb: &str, v: Value) -> bool {
        match within(&sent(verb, v)) {
            Ok(()) => true,
            Err(r) => {
                assert_eq!(r.name, "intent.int-out-of-range");
                assert!(r.detail.starts_with("parameter 1: "), "{}", r.detail);
                false
            }
        }
    }

    #[test]
    fn a_place_and_any_other_number_is_taken_to_its_most_and_refused_past_it() {
        for side in [1, -1] {
            for verb in ["eden:walk", "carrier:steer"] {
                assert!(taken(verb, list(&[side * PLACE, 0, side * PLACE])));
                assert!(!taken(verb, list(&[0, side * (PLACE + 1)])));
            }
            // A time, an amount or an angle: by itself, by its name among an act's, and deeper.
            for of in [
                |v| n(v),
                |v| {
                    Value::Array(vec![Value::Array(vec![
                        Value::Bytes(b"grams".to_vec()),
                        n(v),
                    ])])
                },
                |v| {
                    Value::Map(BTreeMap::from([(
                        4,
                        Value::Map(BTreeMap::from([(2, n(v))])),
                    )]))
                },
            ] {
                assert!(taken("eden:pour", of(side * NUMBER)));
                assert!(!taken("eden:pour", of(side * (NUMBER + 1))));
            }
        }
        for end in [
            n(i64::MAX),
            n(i64::MIN),
            Value::Uint(u64::MAX),
            Value::Nint(u64::MAX),
        ] {
            assert!(!taken("eden:pour", end.clone()));
            assert!(!taken(
                "souls:edit",
                Value::Array(vec![Value::Array(vec![end])])
            ));
        }
    }

    #[test]
    fn an_edits_list_with_a_time_in_it_is_taken() {
        let now = 1_798_835_904_976_016;
        assert!(taken("souls:edit", Value::Array(vec![list(&[5, -1, now])])));
    }

    #[test]
    fn what_an_act_falls_back_to_is_judged_too() {
        let mut i = sent("eden:walk", list(&[0, 0, 0]));
        i.fallbacks.push(Fallback {
            verb: i.verb.clone(),
            target: None,
            parameters: BTreeMap::from([(1, list(&[i64::MAX, 0, 0]))]),
            resources: Vec::new(),
        });
        assert!(within(&i).is_err());
    }

    /// The farthest number under a key of a place in `v`.
    fn farthest(v: &Json, place: bool) -> i128 {
        match v {
            Json::Obj(o) => (o.iter())
                .map(|(k, v)| farthest(v, ["p", "at", "path", "area", "bounds"].contains(&&**k)))
                .max()
                .unwrap_or(0),
            Json::Arr(a) => a.iter().map(|v| farthest(v, place)).max().unwrap_or(0),
            Json::Int(n) if place => n.abs(),
            _ => 0,
        }
    }

    /// The largest world there is a template of, and the largest ground there can be, with room to spare.
    #[test]
    fn every_place_of_the_largest_world_is_taken() {
        let text = include_str!("../../../../worlds/templates/mars-bombay-beach.json");
        let far = farthest(&json::parse(text).unwrap(), false);
        assert!(far >= 2_048, "{far} m");
        let ground = i128::from(replica::edit::reach::GROUND_MOST_MM) / 1_000;
        for metres in [far, ground] {
            let um = i64::try_from(metres * 1_000_000).unwrap();
            assert!(taken("eden:walk", list(&[um, 0, -um])));
            assert!(um * 6 <= PLACE, "{metres} m");
        }
    }
}
