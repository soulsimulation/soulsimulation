//! What a kind's entry says one of its state fields takes (#9928): `true` or `false`, a whole number from its `min` to
//! its `max`, or one of the names it lists. The creator's client holds a value it is given by name to the same rule
//! before it sends one (`state.value`), in the same words. Pure: an entry and a value in; whether the field takes it,
//! and the value that it takes instead, out.
//!
//! - **Judged:** `bool`, `int`, `duration` and `enum` fields. A yes or no is kept as 1 or 0. An `enum`'s value is kept
//!   as a name in its kind's namespace (`eden:waiting`) and read by the name after it, so a name of any namespace, or
//!   of none, is taken as it is.
//! - **Not judged:** text, a list, a schedule, an amount that changes with time, a number no field of the entry has.
//! - **A thing an act makes** ([`made`], #11041) is given only judged fields: the rest is refused where it is written.

use crate::encode::{Name, Value};
use crate::rules::json::Value as Json;

/// A value that its field does not take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// What the field takes, in words: `eden:campfire's fuel is a whole number, 0 to 6`.
    pub takes: String,
    /// The value given, in words.
    pub given: String,
    /// The value it takes instead: a number's nearest limit; the entry's default for a value of another type or a name
    /// not on the list.
    pub instead: Value,
    /// That value in words.
    pub becomes: String,
}

impl Wrong {
    /// Why the value is refused.
    pub fn refusal(&self) -> String {
        format!("{}, not {}", self.takes, self.given)
    }

    /// What became of the value.
    pub fn brought(&self) -> String {
        format!("{}: {} becomes {}", self.takes, self.given, self.becomes)
    }
}

/// What a judged field takes.
enum Takes<'a> {
    Flag,
    Whole(Option<i128>, Option<i128>),
    One(Vec<&'a str>),
}

/// The name after a name's namespace.
fn bare(t: &str) -> &str {
    t.split_once(':').map_or(t, |(_, b)| b)
}

/// The most characters of a given name that are said back.
const NAME_SAID: usize = 60;

/// A value in words.
fn words(v: &Value) -> String {
    match v {
        Value::Uint(n) => n.to_string(),
        Value::Nint(n) => (-1 - i128::from(*n)).to_string(),
        Value::Text(t) if bare(t.as_str()).is_empty() => "an empty name".to_owned(),
        Value::Text(t) => bare(t.as_str()).chars().take(NAME_SAID).collect(),
        Value::Bytes(_) => "bytes".to_owned(),
        Value::Array(_) => "a list".to_owned(),
        Value::Map(_) => "a record".to_owned(),
    }
}

fn whole(v: &Value) -> Option<i128> {
    match v {
        Value::Uint(n) => Some(i128::from(*n)),
        Value::Nint(n) => Some(-1 - i128::from(*n)),
        _ => None,
    }
}

fn number(n: i128) -> Option<Value> {
    match u64::try_from(n) {
        Ok(u) => Some(Value::Uint(u)),
        Err(_) => u64::try_from(-1 - n).ok().map(Value::Nint),
    }
}

impl<'a> Takes<'a> {
    fn of(def: &'a Json) -> Option<Takes<'a>> {
        let bound = |k: &str| match def.get(k) {
            Some(Json::Int(n)) => Some(*n),
            _ => None,
        };
        match def.get("type")?.str()? {
            "bool" => Some(Takes::Flag),
            "int" => Some(Takes::Whole(bound("min"), bound("max"))),
            "duration" => Some(Takes::Whole(bound("min").or(Some(0)), bound("max"))),
            "enum" => {
                let values = def.get("values")?.arr()?.iter().filter_map(Json::str);
                Some(Takes::One(values.collect()))
            }
            _ => None,
        }
    }

    fn takes(&self, v: &Value) -> bool {
        match (self, v) {
            (Takes::Flag, Value::Uint(b)) => *b <= 1,
            (Takes::Whole(least, most), v) => whole(v).is_some_and(|n| {
                least.is_none_or(|least| n >= least) && most.is_none_or(|most| n <= most)
            }),
            (Takes::One(values), Value::Text(t)) => {
                // (a kind may list them with their namespace)
                values.iter().any(|v| bare(v) == bare(t.as_str()))
            }
            _ => false,
        }
    }

    fn words(&self) -> String {
        match self {
            Takes::Flag => "true or false".to_owned(),
            Takes::Whole(None, None) => "a whole number".to_owned(),
            Takes::Whole(Some(least), None) => format!("a whole number, {least} or more"),
            Takes::Whole(None, Some(most)) => format!("a whole number, {most} at most"),
            Takes::Whole(Some(least), Some(most)) => format!("a whole number, {least} to {most}"),
            Takes::One(values) => format!("one of {}", values.join(", ")),
        }
    }

    /// The entry's default as the log holds it, when it is one the field takes.
    fn entrys_default(&self, def: &Json, namespace: &str) -> Option<Value> {
        let v = match def.get("default")? {
            Json::Bool(b) => Value::Uint(u64::from(*b)),
            Json::Int(n) => number(*n)?,
            Json::Str(s) => Value::Text(Name::new(&format!("{namespace}:{}", bare(s)))?),
            _ => return None,
        };
        self.takes(&v).then_some(v)
    }

    /// The value that the field takes in place of `v`.
    fn instead(&self, v: &Value, def: &Json, namespace: &str) -> Option<Value> {
        if let (Takes::Whole(least, most), Some(n)) = (self, whole(v)) {
            // With limits that cross no number is taken, so none is given.
            let n = least.map_or(n, |least| n.max(least));
            let n = most.map_or(n, |most| n.min(most));
            return number(n).filter(|v| self.takes(v));
        }
        self.entrys_default(def, namespace)
    }
}

/// Why field `n` of a thing whose entry is `entry` does not take `v`, and what it takes instead; none when it takes it,
/// when the field is not one that is judged, and when the entry gives nothing to put in the value's place.
pub fn wrong(entry: &Json, n: u64, v: &Value) -> Option<Wrong> {
    let kind = entry.get("kind")?.str()?;
    let (name, def) = entry
        .get("state")?
        .obj()?
        .iter()
        .find(|(_, def)| def.get("n") == Some(&Json::Int(i128::from(n))))?;
    let takes = Takes::of(def)?;
    if takes.takes(v) {
        return None;
    }
    let namespace = kind.split_once(':').map_or("souls", |(ns, _)| ns);
    let instead = takes.instead(v, def, namespace)?;
    Some(Wrong {
        takes: format!("{kind}'s {name} is {}", takes.words()),
        given: words(v),
        becomes: match (&takes, &instead) {
            (Takes::Flag, Value::Uint(b)) => (*b == 1).to_string(),
            _ => words(&instead),
        },
        instead,
    })
}

/// A written value in words.
fn written(v: &Json) -> String {
    match v {
        Json::Bool(b) => b.to_string(),
        Json::Int(n) => n.to_string(),
        Json::Str(s) if bare(s).is_empty() => "an empty name".to_owned(),
        Json::Str(s) => bare(s).chars().take(NAME_SAID).collect(),
        _ => "that".to_owned(),
    }
}

/// Why no thing of the kind whose entry is `entry` is made with its field `name` at `to`, as the `set` of a `create`
/// writes it (#11041), in words that say what to write; none when one is. A new thing is given the fields judged here
/// and no other. What an argument of the act gives is only known when it is done.
pub fn made(entry: &Json, name: &str, to: &Json) -> Option<String> {
    let kind = entry.get("kind")?.str()?;
    let fields = entry.get("state").and_then(Json::obj).unwrap_or(&[]);
    let Some(takes) = (fields.iter().find(|(n, _)| n == name)).and_then(|(_, d)| Takes::of(d))
    else {
        let given: Vec<&str> = (fields.iter())
            .filter(|(_, d)| Takes::of(d).is_some())
            .map(|(n, _)| n.as_str())
            .collect();
        return Some(if given.is_empty() {
            format!("a new {kind} is given no field, {name} among them")
        } else {
            format!("a new {kind} is given {}, not {name}", given.join(", "))
        });
    };
    let v = match (&takes, to) {
        (_, Json::Obj(_)) => return None,
        (Takes::Flag, Json::Bool(b)) => Some(Value::Uint(u64::from(*b))),
        (Takes::Whole(..), Json::Int(n)) => number(*n),
        (Takes::One(_), Json::Str(s)) => Name::new(&format!("souls:{}", bare(s))).map(Value::Text),
        _ => None,
    };
    if v.is_some_and(|v| takes.takes(&v)) {
        return None;
    }
    Some(format!(
        "{kind}'s {name} is {}, not {}",
        takes.words(),
        written(to)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = r#"{"kind": "eden:stove", "state": {
        "lit": {"n": 28, "type": "bool", "default": false},
        "fuel": {"n": 29, "type": "int", "default": 1, "min": 0, "max": 6},
        "heat": {"n": 30, "type": "int", "default": 20, "min": -40},
        "stage": {"n": 31, "type": "enum", "values": ["waiting", "cooking"], "default": "waiting"},
        "note": {"n": 32, "type": "text", "default": null},
        "left": {"n": 33, "type": "duration", "default": 0},
        "water": {"n": 34, "type": "timed", "default": {"value": 0, "per_s": -1, "set_us": 0}, "max": 10},
        "odd": {"n": 35, "type": "int", "default": 9, "min": 5, "max": 3},
        "any": {"n": 36, "type": "int", "default": 0},
        "taste": {"n": 37, "type": "enum", "values": ["eden:plain", "eden:minty"], "default": "eden:plain"}
    }}"#;

    fn name(t: &str) -> Value {
        Value::Text(Name::new(t).unwrap())
    }

    /// What becomes of `v` in field `n`: none when it is taken as it is.
    fn said(n: u64, v: &Value) -> Option<(String, Value)> {
        let entry = crate::rules::json::parse(ENTRY).unwrap();
        wrong(&entry, n, v).map(|w| (w.brought(), w.instead))
    }

    #[test]
    fn i9928_a_value_the_field_takes_is_left_as_it_is() {
        for (n, v) in [
            (28, Value::Uint(0)),
            (28, Value::Uint(1)),
            (29, Value::Uint(0)),
            (29, Value::Uint(6)),
            (30, Value::Nint(39)),
            (30, Value::Uint(u64::MAX)),
            (31, name("eden:cooking")),
            // As a client sends a name given with no namespace, and as a kind of another namespace writes it.
            (31, name("cooking")),
            (31, name("mars:cooking")),
            (33, Value::Uint(5)),
            (36, Value::Nint(u64::MAX)),
            // Its list has the names with their namespace.
            (37, name("eden:minty")),
            (37, name("minty")),
        ] {
            assert_eq!(said(n, &v), None, "field {n} takes {v:?}");
        }
    }

    #[test]
    fn i9928_a_wrong_value_is_told_with_what_the_field_takes_and_brought_to_it() {
        let fuel = "eden:stove's fuel is a whole number, 0 to 6";
        let stage = "eden:stove's stage is one of waiting, cooking";
        for (n, v, takes, became, instead) in [
            (29, Value::Uint(99), fuel, "99 becomes 6", Value::Uint(6)),
            (29, Value::Nint(0), fuel, "-1 becomes 0", Value::Uint(0)),
            (29, name("plenty"), fuel, "plenty becomes 1", Value::Uint(1)),
            (
                30,
                Value::Nint(99),
                "eden:stove's heat is a whole number, -40 or more",
                "-100 becomes -40",
                Value::Nint(39),
            ),
            (
                28,
                name("yes"),
                "eden:stove's lit is true or false",
                "yes becomes false",
                Value::Uint(0),
            ),
            (
                31,
                name("eden:burnt"),
                stage,
                "burnt becomes waiting",
                name("eden:waiting"),
            ),
            (
                31,
                Value::Uint(1),
                stage,
                "1 becomes waiting",
                name("eden:waiting"),
            ),
            (
                33,
                Value::Nint(4),
                "eden:stove's left is a whole number, 0 or more",
                "-5 becomes 0",
                Value::Uint(0),
            ),
            (
                36,
                Value::Array(Vec::new()),
                "eden:stove's any is a whole number",
                "a list becomes 0",
                Value::Uint(0),
            ),
        ] {
            assert_eq!(said(n, &v), Some((format!("{takes}: {became}"), instead)));
        }
        let entry = crate::rules::json::parse(ENTRY).unwrap();
        assert_eq!(
            wrong(&entry, 29, &Value::Uint(99)).unwrap().refusal(),
            "eden:stove's fuel is a whole number, 0 to 6, not 99"
        );
    }

    #[test]
    fn i9928_what_has_a_form_of_its_own_or_nothing_to_put_in_its_place_is_not_judged() {
        for (n, v) in [
            (32, name("eden:words")),
            (34, Value::Uint(99)),
            (40, Value::Uint(99)),
            (35, Value::Uint(4)),
        ] {
            assert_eq!(said(n, &v), None, "field {n} with {v:?}");
        }
    }

    #[test]
    fn i11041_a_new_thing_is_given_the_fields_its_kind_has_at_values_they_take() {
        let entry = crate::rules::json::parse(ENTRY).unwrap();
        let says =
            |name: &str, to: &str| made(&entry, name, &crate::rules::json::parse(to).unwrap());
        for (name, to) in [
            ("lit", "true"),
            ("fuel", "0"),
            ("fuel", "6"),
            ("heat", "-40"),
            ("stage", r#""cooking""#),
            ("stage", r#""eden:cooking""#),
            ("left", "0"),
            ("taste", r#""minty""#),
            ("taste", r#""eden:minty""#),
            // Given by an argument of the act: known when it is done.
            ("stage", r#"{"arg": "stage"}"#),
        ] {
            assert_eq!(says(name, to), None, "{name} at {to}");
        }
        let given = "a new eden:stove is given lit, fuel, heat, stage, left, odd, any, taste, not";
        for (name, to, words) in [
            ("lid", "true", format!("{given} lid")),
            ("note", r#""hot""#, format!("{given} note")),
            ("water", "3", format!("{given} water")),
            ("lid", r#"{"arg": "lid"}"#, format!("{given} lid")),
            (
                "lit",
                "1",
                "eden:stove's lit is true or false, not 1".to_owned(),
            ),
            (
                "fuel",
                "7",
                "eden:stove's fuel is a whole number, 0 to 6, not 7".to_owned(),
            ),
            (
                "fuel",
                "true",
                "eden:stove's fuel is a whole number, 0 to 6, not true".to_owned(),
            ),
            (
                "left",
                "-1",
                "eden:stove's left is a whole number, 0 or more, not -1".to_owned(),
            ),
            (
                "stage",
                r#""burnt""#,
                "eden:stove's stage is one of waiting, cooking, not burnt".to_owned(),
            ),
        ] {
            assert_eq!(says(name, to), Some(words), "{name} at {to}");
        }
        let bare = crate::rules::json::parse(r#"{"kind": "eden:stone"}"#).unwrap();
        let none = "a new eden:stone is given no field, lit among them";
        assert_eq!(made(&bare, "lit", &Json::Bool(true)).as_deref(), Some(none));
    }
}
