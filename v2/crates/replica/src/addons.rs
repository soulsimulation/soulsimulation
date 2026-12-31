//! A world's own rules with code (#10895), as its root names them. A rule is a code hatch's module ([`crate::hatch`]) that
//! answers one [`Question`] the core asks. The world's host sets it (`worldd addon`) and it counts from the next start:
//! the world writes the field itself, at the first tick of a start whose rules are not those its root names, so its record
//! says which rules it goes by and since when. A world that was never given one holds no such field. A module's file is in
//! the world's folder, never in its record.

use crate::encode::{Name, Value};
use crate::time::Micros;
use std::collections::BTreeMap;

/// The world's own rules, on its root: `{1: {1: ["rule:" and its name, module], 2: ["rule:" and its name, module,
/// since]}, 2: since}`, each rule in the inner map under its question ([`Question::key`]). That map is empty once the world
/// goes by the core alone again. The outer `since` is the weather's: when it began to go by its rule, or by the core
/// again. Written by the world alone; an edit that sets it is refused [`REFUSED`].
pub const F_ADDONS: u64 = 170;
/// What stands before a rule's name in [`F_ADDONS`]: a text of the record is a name with a namespace.
const NAMESPACE: &str = "rule:";
/// The refusal of an edit that sets [`F_ADDONS`].
pub const REFUSED: &str = "edit.world-addons";

/// A question of the core that a world's own rule may answer. The core's own answer stands wherever no rule is set, and
/// wherever one fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Question {
    /// What weather a day has (#10895).
    Weather,
    /// How fast a Soul goes on the walk it starts now (#11543).
    Pace,
    /// Whether a Soul may do the act it asks for now (#11558).
    Act,
}

impl Question {
    /// Every question open, in the order they are told.
    pub const ALL: [Question; 3] = [Question::Weather, Question::Pace, Question::Act];

    /// Its rule's place in [`F_ADDONS`]'s inner map.
    fn key(self) -> u64 {
        match self {
            Question::Weather => 1,
            Question::Pace => 2,
            Question::Act => 3,
        }
    }

    /// The one word it is called by: in the world's files, in the command that sets a rule and in what the host is told.
    pub fn word(self) -> &'static str {
        match self {
            Question::Weather => "weather",
            Question::Pace => "pace",
            Question::Act => "act",
        }
    }
}

/// A rule: what its author calls it, and its module, named by the hash of its bytes (a SHA-256 multihash).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: Name,
    pub module: Vec<u8>,
}

/// The rules a world goes by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Each question's rule, and since when it answers.
    pub rules: BTreeMap<Question, (Named, Micros)>,
    /// Since when the weather goes by what it goes by, a rule or the core.
    pub weather_since: Micros,
}

impl Held {
    /// The rule for `question` from `now` on, or none in its place.
    pub fn set(&mut self, question: Question, rule: Option<Named>, now: Micros) {
        if question == Question::Weather {
            self.weather_since = now;
        }
        match rule {
            Some(rule) => self.rules.insert(question, (rule, now)),
            None => self.rules.remove(&question),
        };
    }

    /// The rule for `question`.
    pub fn named(&self, question: Question) -> Option<&Named> {
        self.rules.get(&question).map(|(named, _)| named)
    }
}

fn at(since: Micros) -> Value {
    Value::Uint(u64::try_from(since).unwrap_or(0))
}

/// [`F_ADDONS`]'s value for `held`.
pub fn value(held: &Held) -> Value {
    let row = |(q, (rule, since)): (&Question, &(Named, Micros))| {
        let name = Name::new(&format!("{NAMESPACE}{}", rule.name.as_str())).expect("two names");
        let mut row = vec![Value::Text(name), Value::Bytes(rule.module.clone())];
        if *q != Question::Weather {
            row.push(at(*since));
        }
        (q.key(), Value::Array(row))
    };
    Value::Map(BTreeMap::from([
        (1, Value::Map(held.rules.iter().map(row).collect())),
        (2, at(held.weather_since)),
    ]))
}

/// The rules a root's fields name: none when they hold no [`F_ADDONS`], an error when the field does not read as [`value`]
/// writes it. A question this engine does not have (a newer one's) is passed over: nothing here asks it.
pub fn read(fields: &BTreeMap<u64, Value>) -> Result<Held, String> {
    let Some(v) = fields.get(&F_ADDONS) else {
        return Ok(Held::default());
    };
    let bad = || "a world's rules are {1: {question: [name, module, since]}, 2: since}".to_owned();
    let since = |v: &Value| match v {
        Value::Uint(t) => Micros::try_from(*t).map_err(|_| bad()),
        _ => Err(bad()),
    };
    let Value::Map(m) = v else {
        return Err(bad());
    };
    let (Some(Value::Map(rows)), Some(weather)) = (m.get(&1), m.get(&2)) else {
        return Err(bad());
    };
    let mut held = Held {
        weather_since: since(weather)?,
        ..Held::default()
    };
    for q in Question::ALL {
        let Some(row) = rows.get(&q.key()) else {
            continue;
        };
        let Value::Array(row) = row else {
            return Err(bad());
        };
        let (name, module, from) = match (q, &row[..]) {
            (Question::Weather, [Value::Text(name), Value::Bytes(module)]) => {
                (name, module, held.weather_since)
            }
            (_, [Value::Text(name), Value::Bytes(module), from]) if q != Question::Weather => {
                (name, module, since(from)?)
            }
            _ => return Err(bad()),
        };
        let name = (name.as_str().strip_prefix(NAMESPACE))
            .and_then(Name::new)
            .ok_or_else(bad)?;
        let module = module.clone();
        held.rules.insert(q, (Named { name, module }, from));
    }
    Ok(held)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(name: &str) -> Named {
        Named {
            name: Name::new(name).unwrap(),
            module: vec![0x12, 32, 7],
        }
    }

    #[test]
    fn a_worlds_rules_read_back_as_written() {
        let of = |v| read(&BTreeMap::from([(F_ADDONS, v)]));
        assert_eq!(read(&BTreeMap::new()), Ok(Held::default()));
        let mut held = Held::default();
        // The weather's as it has always been written, a name and a module, its time beside the map.
        held.set(Question::Weather, Some(rule("evening_rain")), 5);
        let row = vec![
            Value::Text(Name::new("rule:evening_rain").unwrap()),
            Value::Bytes(vec![0x12, 32, 7]),
        ];
        let was = Value::Map(BTreeMap::from([
            (1, Value::Map(BTreeMap::from([(1, Value::Array(row))]))),
            (2, Value::Uint(5)),
        ]));
        assert_eq!(value(&held), was);
        assert_eq!(of(was), Ok(held.clone()));
        // Another rule set later says its own time, and the weather's stays.
        held.set(Question::Pace, Some(rule("rain_hurry")), 9);
        let both = value(&held);
        assert_eq!(crate::effects::not_a_name(&both), None, "the log takes it");
        assert_eq!(of(both), Ok(held.clone()));
        assert_eq!(held.rules[&Question::Weather].1, 5);
        held.set(Question::Act, Some(rule("one_each")), 11);
        assert_eq!(of(value(&held)), Ok(held.clone()), "a third beside them");
        held.set(Question::Act, None, 11);
        // And stays when the weather goes back to the core.
        held.set(Question::Weather, None, 12);
        let one = of(value(&held)).unwrap();
        assert_eq!(one, held);
        assert_eq!((one.weather_since, one.rules[&Question::Pace].1), (12, 9));
        assert_eq!(one.named(Question::Weather), None);
    }

    #[test]
    fn what_no_world_wrote_does_not_read_and_a_newer_question_is_passed_over() {
        let of = |v| read(&BTreeMap::from([(F_ADDONS, v)]));
        let rows = |rows: Vec<(u64, Value)>| {
            Value::Map(BTreeMap::from([
                (1, Value::Map(rows.into_iter().collect())),
                (2, Value::Uint(3)),
            ]))
        };
        let name = || Value::Text(Name::new("rule:one").unwrap());
        let odd = Value::Map(BTreeMap::from([(1, Value::Uint(3))]));
        let short = rows(vec![(2, Value::Array(vec![name(), Value::Bytes(vec![1])]))]);
        for bad in [Value::Uint(3), odd, rows(vec![(1, Value::Uint(3))]), short] {
            assert!(of(bad).is_err());
        }
        let newer = rows(vec![(9, Value::Uint(3))]);
        assert_eq!(of(newer).unwrap().rules, BTreeMap::new());
    }
}
