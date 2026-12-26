//! A world's own rules with code (#10895), as its root names them. A rule is a code hatch's module ([`crate::hatch`]) that
//! answers one question the core asks; one question is open, what weather a day has. The world's host sets it
//! (`worldd addon`) and it counts from the next start: the world writes the field itself, at the first tick of a start
//! whose rule is not the one its root names, so its record says which rule it goes by and since when. A world that was
//! never given one holds no such field. The module's file is in the world's folder, never in its record.

use crate::encode::{Name, Value};
use crate::time::Micros;
use std::collections::BTreeMap;

/// The world's own rules, on its root: `{1: {1: ["rule:" and its name, module]}, 2: since}`, the weather's rule under 1 of the inner map,
/// which is empty once the world goes by the core's own again. Written by the world alone; an edit that sets it is
/// refused [`REFUSED`].
pub const F_ADDONS: u64 = 170;
/// What stands before a rule's name in [`F_ADDONS`]: a text of the record is a name with a namespace.
const NAMESPACE: &str = "rule:";
/// The refusal of an edit that sets [`F_ADDONS`].
pub const REFUSED: &str = "edit.world-addons";

/// A rule: what its author calls it, and its module, named by the hash of its bytes (a SHA-256 multihash).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: Name,
    pub module: Vec<u8>,
}

/// [`F_ADDONS`]'s value: the weather's rule, or none, since world time `since`.
pub fn value(weather: Option<&Named>, since: Micros) -> Value {
    let rules = weather.map(|r| {
        let name = Name::new(&format!("{NAMESPACE}{}", r.name.as_str())).expect("two names");
        let row = vec![Value::Text(name), Value::Bytes(r.module.clone())];
        (1, Value::Array(row))
    });
    Value::Map(BTreeMap::from([
        (1, Value::Map(rules.into_iter().collect())),
        (2, Value::Uint(u64::try_from(since).unwrap_or(0))),
    ]))
}

/// The weather's rule a root's fields name and since when: none when they name none, an error when the field does not
/// read as [`value`] writes it.
pub fn read(fields: &BTreeMap<u64, Value>) -> Result<Option<(Named, Micros)>, String> {
    let Some(v) = fields.get(&F_ADDONS) else {
        return Ok(None);
    };
    let bad = || "a world's rules are {1: {1: [name, module]}, 2: since}".to_owned();
    let Value::Map(m) = v else {
        return Err(bad());
    };
    let (Some(Value::Map(rules)), Some(Value::Uint(since))) = (m.get(&1), m.get(&2)) else {
        return Err(bad());
    };
    let Some(rule) = rules.get(&1) else {
        return Ok(None);
    };
    if let Value::Array(row) = rule
        && let [Value::Text(name), Value::Bytes(module)] = &row[..]
        && let Some(name) = name.as_str().strip_prefix(NAMESPACE).and_then(Name::new)
    {
        let module = module.clone();
        let since = Micros::try_from(*since).map_err(|_| bad())?;
        return Ok(Some((Named { name, module }, since)));
    }
    Err(bad())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worlds_rule_reads_back_as_written() {
        let of = |v| read(&BTreeMap::from([(F_ADDONS, v)]));
        let rule = Named {
            name: Name::new("evening_rain").unwrap(),
            module: vec![0x12, 32, 7],
        };
        let set = value(Some(&rule), 5);
        assert_eq!(crate::effects::not_a_name(&set), None, "the log takes it");
        assert_eq!(of(set), Ok(Some((rule, 5))));
        assert_eq!(of(value(None, 5)), Ok(None));
        assert_eq!(read(&BTreeMap::new()), Ok(None));
        let odd = Value::Map(BTreeMap::from([(1, Value::Uint(3))]));
        for bad in [Value::Uint(3), odd] {
            assert!(of(bad).is_err());
        }
    }
}
