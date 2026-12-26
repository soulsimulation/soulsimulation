//! What a line says of itself (#10182): the stops a thing that goes from stop to stop makes, in their order, which one is
//! next, and whom it waits for, on the thing's own node ([`F_CALLS`]). Its times are not said here: they are read from its
//! course ([`super::stops`], each call's `station`), so nothing is written while it goes.
//!
//! - **Stored** as `{1: [[station, stop], ...], 2: at, 3: next, 4: [who, until], 5: name, 6: words, 7: first, 8: place}`: 1, the calls of
//!   one lap in the order it makes them, each the station of its course and the thing it stands at there (there and back,
//!   a stop between the ends comes twice); 2, the call it stands at, by its place in 1, absent on its way; 3, the call it
//!   makes next; 4, whom or what it waits for, [`SOMEBODY`] for one that not everybody may be told of, and `until`; 5 and
//!   6, why it runs no line, in a refusal's name and words, both as bytes, with nothing else; 7, on a thing that is hauled
//!   behind another, that other: its calls are the same, each at a station of its own course; 8, the number of the place it is
//!   driven from while nobody sits there (#10926): it goes no farther than its next stop, or stands at this one, waiting for
//!   [`SOMEBODY`], and leaves at no time it could name. A reader that does not know 8 promises no time there for the wait.
//!   At a stop, `until` is when it leaves without the one who walks to it; without one that body is getting on or off, or
//!   something is in its way, and it stays for as long as that lasts. Between two stops, `until` is when it is put down
//!   there, if it still stands; without one it has been, and its riders may get off.
//! - **Ids only.** A stop's name is its own, read from its node by who may see it.
//!
//! A node without the field, or with an empty map, is no line.

use std::collections::BTreeMap;

use crate::effects::read_id;
use crate::encode::{Name, Value};
use crate::ids::Id;
use crate::sky::{as_int, int};
use crate::time::Micros;

/// A line's calls (the module's notes).
pub const F_CALLS: u64 = 114;

/// The word that stands for a body not everybody may be told of, as every public note has it.
const SOMEBODY: &str = "souls:somebody";

fn somebody() -> Value {
    Name::new(SOMEBODY).map_or(Value::Uint(0), Value::Text)
}

/// One call of a line's lap: the station of its course, and the thing it stands at there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    pub station: usize,
    pub stop: Id,
}

/// What a line says of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calls {
    pub calls: Vec<Call>,
    /// The call it stands at, and the one it makes next, each by its place in `calls`.
    pub at: Option<usize>,
    pub next: Option<usize>,
    /// Whom it waits for, `None` for one that not everybody may be told of, and until when at most.
    pub waits: Option<(Option<Id>, Option<Micros>)>,
    /// Why it runs no line: a refusal's name and its words.
    pub fault: Option<(Name, String)>,
    /// The thing it is hauled behind.
    pub behind: Option<Id>,
    /// The number of the place it is driven from, while nobody drives it.
    pub alone: Option<u64>,
}

/// Whether the line whose [`F_CALLS`] is `v` is on its way between two stops, not put down: where its thing was put last
/// is not where it is.
pub fn on_its_way(v: &Value) -> bool {
    let Value::Map(m) = v else { return false };
    let put = matches!(m.get(&4), Some(Value::Array(row)) if row.len() == 1);
    m.contains_key(&1) && !m.contains_key(&2) && !put
}

impl Calls {
    pub fn to_value(&self) -> Value {
        let n = |k: usize| Value::Uint(k as u64);
        let mut m = BTreeMap::new();
        if !self.calls.is_empty() {
            let rows = self
                .calls
                .iter()
                .map(|c| Value::Array(vec![n(c.station), c.stop.to_value()]));
            m.insert(1, Value::Array(rows.collect()));
        }
        m.extend(self.at.map(|k| (2, n(k))));
        m.extend(self.next.map(|k| (3, n(k))));
        if let Some((who, until)) = &self.waits {
            let mut row = vec![who.map_or_else(somebody, |id| id.to_value())];
            row.extend(until.map(int));
            m.insert(4, Value::Array(row));
        }
        if let Some((name, words)) = &self.fault {
            m.insert(5, Value::Bytes(name.as_str().as_bytes().to_vec()));
            m.insert(6, Value::Bytes(words.clone().into_bytes()));
        }
        m.extend(self.behind.map(|first| (7, first.to_value())));
        m.extend(self.alone.map(|place| (8, Value::Uint(place))));
        Value::Map(m)
    }

    /// The calls a node's field holds; `None` for an empty map or anything else.
    pub fn read(v: &Value) -> Option<Calls> {
        let Value::Map(m) = v else { return None };
        if m.is_empty() {
            return None;
        }
        let n = |v: &Value| match v {
            Value::Uint(k) => usize::try_from(*k).ok(),
            _ => None,
        };
        let calls = match m.get(&1) {
            None => Vec::new(),
            Some(Value::Array(rows)) => rows
                .iter()
                .map(|r| match r {
                    Value::Array(r) => match r.as_slice() {
                        [station, stop, ..] => Some(Call {
                            station: n(station)?,
                            stop: read_id(stop).ok()?,
                        }),
                        _ => None,
                    },
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?,
            Some(_) => return None,
        };
        let one = |k: u64| -> Option<Option<usize>> {
            match m.get(&k) {
                None => Some(None),
                Some(v) => n(v).filter(|k| *k < calls.len()).map(Some),
            }
        };
        let (at, next) = (one(2)?, one(3)?);
        let waits = match m.get(&4) {
            None => None,
            Some(Value::Array(r)) => {
                let who = match r.first()? {
                    who if *who == somebody() => None,
                    id => Some(read_id(id).ok()?),
                };
                Some((who, r.get(1).and_then(as_int)))
            }
            Some(_) => return None,
        };
        let fault = match (m.get(&5), m.get(&6)) {
            (Some(Value::Bytes(name)), Some(Value::Bytes(words))) => {
                let text = |b: &Vec<u8>| String::from_utf8(b.clone()).ok();
                Some((Name::new(&text(name)?)?, text(words)?))
            }
            (None, None) => None,
            _ => return None,
        };
        let behind = match m.get(&7) {
            None => None,
            Some(first) => Some(read_id(first).ok()?),
        };
        let alone = match m.get(&8) {
            None => None,
            Some(Value::Uint(place)) => Some(*place),
            Some(_) => return None,
        };
        Some(Calls {
            calls,
            at,
            next,
            waits,
            fault,
            behind,
            alone,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Scope;

    #[test]
    fn what_a_line_says_reads_back_and_half_of_it_does_not() {
        let id = |n| Id::new(Scope([3; 16]), n).unwrap();
        let calls = |k: usize| Call {
            station: 7 * k,
            stop: id(k as u64 + 1),
        };
        let runs = Calls {
            calls: (0..4).map(calls).collect(),
            at: Some(3),
            next: Some(0),
            waits: Some((Some(id(9)), Some(-5))),
            fault: None,
            behind: None,
            alone: None,
        };
        let hauled = Calls {
            behind: Some(id(8)),
            ..runs.clone()
        };
        let under_way = Calls {
            at: None,
            waits: Some((Some(id(9)), None)),
            ..runs.clone()
        };
        let none = Calls {
            fault: Name::new("line-few-stops").map(|n| (n, "one of the 2 stops".to_owned())),
            ..Calls::default()
        };
        // Between two stops, for one in its way: until it is put down there it is on its way, and then it stands.
        let held = Calls {
            waits: Some((None, Some(7))),
            ..under_way.clone()
        };
        let goes = Calls {
            waits: None,
            ..under_way.clone()
        };
        // Nobody drives it: it stands at its stop for somebody, or rolls to the next.
        let stands = Calls {
            waits: Some((None, None)),
            alone: Some(4),
            ..runs.clone()
        };
        let rolls = Calls {
            alone: Some(4),
            ..goes.clone()
        };
        for (c, goes) in [
            (runs.clone(), false),
            (hauled, false),
            (under_way, false),
            (held, true),
            (goes, true),
            (stands, false),
            (rolls, true),
            (none, false),
        ] {
            assert_eq!(on_its_way(&c.to_value()), goes, "{c:?}");
            assert_eq!(Calls::read(&c.to_value()), Some(c));
        }
        assert_eq!(Calls::read(&Calls::default().to_value()), None);
        // A call that is not in its list.
        let beyond = Calls {
            next: Some(4),
            ..runs
        };
        assert_eq!(Calls::read(&beyond.to_value()), None);
    }
}
