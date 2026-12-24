//! A value without the things a reader is not told of (#9226). A node's fields and an event's name others by id: an
//! activity its members, a crew its load, a walker the body it gives way to. Where one named is hidden from a reader
//! (in a closed container, `worldd::closed`), the reader's copy has the value without it, as it has no link to it.
//!
//! What goes is told by the value's shape alone, no field by its number, so a field added later is covered:
//!
//! - **A list of ids** loses the id: `[load]` is `[]`, as for none.
//! - **A list of rows** loses the row that names it: a member's row whole, its role, Soul, link and intent with it.
//! - **A row of places**, ids and `0` for a free one (`[first, second]`, a pair), reads `0` there and keeps its place
//!   in the list, and whoever is in its other place.
//! - **Anything else that names it** goes whole: a field that is its id, `[bay, slot]`, `[load, why]`, a map one of
//!   whose values is its id. A field gone reads as one never set.
//!
//! An id is what [`Id::to_value`] writes, a list of 16 bytes and a number; nothing else in a field has that shape.

use std::collections::BTreeMap;

use crate::effects::{Body, Change, Effect, TransferRec, read_id};
use crate::encode::Value;
use crate::ids::Id;
use crate::rules::json::Value as Json;

/// The id `v` is, when it is one.
fn id_of(v: &Value) -> Option<Id> {
    match v {
        Value::Array(pair) => match pair.as_slice() {
            [Value::Bytes(_), Value::Uint(_)] => read_id(v).ok(),
            _ => None,
        },
        _ => None,
    }
}

/// Every id in `v`, at any depth, to `f`.
pub fn ids(v: &Value, f: &mut impl FnMut(Id)) {
    match v {
        Value::Array(items) => match id_of(v) {
            Some(id) => f(id),
            None => items.iter().for_each(|i| ids(i, f)),
        },
        Value::Map(m) => m.values().for_each(|i| ids(i, f)),
        _ => {}
    }
}

/// Whether `v` names an id `hidden` says is.
pub fn names(v: &Value, hidden: &impl Fn(Id) -> bool) -> bool {
    match v {
        Value::Array(items) => match id_of(v) {
            Some(id) => hidden(id),
            None => items.iter().any(|i| names(i, hidden)),
        },
        Value::Map(m) => m.values().any(|i| names(i, hidden)),
        _ => false,
    }
}

/// `v` without what `hidden` says is, by its shape (the module's list); none when it goes whole.
pub fn without(v: &Value, hidden: &impl Fn(Id) -> bool) -> Option<Value> {
    if !names(v, hidden) {
        return Some(v.clone());
    }
    match v {
        _ if id_of(v).is_some() => None,
        Value::Array(items) if items.iter().all(|i| id_of(i).is_some()) => Some(Value::Array(
            items
                .iter()
                .filter(|i| !names(i, hidden))
                .cloned()
                .collect(),
        )),
        Value::Array(items) if listed(items) => Some(Value::Array(
            items.iter().filter_map(|i| row(i, hidden)).collect(),
        )),
        Value::Array(items) => record(items, hidden).map(Value::Array),
        Value::Map(m) => {
            let named = m.values().any(|i| id_of(i).is_some_and(hidden));
            (!named).then(|| {
                let kept = m
                    .iter()
                    .filter_map(|(k, i)| Some((*k, without(i, hidden)?)));
                Value::Map(kept.collect())
            })
        }
        _ => Some(v.clone()),
    }
}

/// Whether `items` are rows: lists or maps that are no ids, each a record of its own.
fn listed(items: &[Value]) -> bool {
    items
        .iter()
        .all(|i| matches!(i, Value::Array(_) | Value::Map(_)) && id_of(i).is_none())
}

/// A row of a list, without what is hidden; none when it goes from the list.
fn row(v: &Value, hidden: &impl Fn(Id) -> bool) -> Option<Value> {
    match v {
        Value::Array(places)
            if places
                .iter()
                .all(|p| *p == Value::Uint(0) || id_of(p).is_some()) =>
        {
            let free = |p: &Value| match names(p, hidden) {
                true => Value::Uint(0),
                false => p.clone(),
            };
            Some(Value::Array(places.iter().map(free).collect()))
        }
        Value::Array(items) => record(items, hidden).map(Value::Array),
        _ => without(v, hidden),
    }
}

/// A record's items by place, none left out: a list of rows in it loses rows, and it goes whole when anything else in
/// it names what is hidden.
fn record(items: &[Value], hidden: &impl Fn(Id) -> bool) -> Option<Vec<Value>> {
    items
        .iter()
        .map(|i| match i {
            Value::Array(rows) if id_of(i).is_none() && listed(rows) => Some(Value::Array(
                rows.iter().filter_map(|r| row(r, hidden)).collect(),
            )),
            _ => (!names(i, hidden)).then(|| i.clone()),
        })
        .collect()
}

/// `fields` without what is hidden: each as [`without`] leaves it, one that goes whole left out.
pub fn fields(m: &BTreeMap<u64, Value>, hidden: &impl Fn(Id) -> bool) -> BTreeMap<u64, Value> {
    m.iter()
        .filter_map(|(k, v)| Some((*k, without(v, hidden)?)))
        .collect()
}

/// Every id the values `e` writes and its events hold, to `f`: what [`entry`] asks `hidden` of.
pub fn entry_ids(e: &Effect, f: &mut impl FnMut(Id)) {
    let changes = match &e.body {
        Body::Changes(cs) => cs.as_slice(),
        _ => &[],
    };
    for c in changes {
        match &c.change {
            Change::Create { fields, .. } => fields.values().for_each(|v| ids(v, f)),
            Change::Set { to, .. } => ids(to, f),
            Change::Rows { rows, .. } => rows.iter().for_each(|v| ids(v, f)),
            _ => {}
        }
    }
    for ev in e.events.iter().flatten() {
        ev.fields.values().for_each(|v| ids(v, f));
    }
}

/// `e` as one is told it who is not told of what is hidden: the values it writes, and its events, without it. An event
/// one of whose fields is its id is about it, and goes; so does a change that writes a field that goes whole. None when
/// nothing is left of it that says anything. What the entry moves, makes or links is not asked here: an entry that
/// touches a hidden node is kept from its reader whole (`worldd::closed::Inside`).
///
/// Two sorts of event stay though a field is a hidden body's id, as neither says where it is: a line said
/// (`souls:said`) keeps who it was said to, its hearers without the hidden; and one addressed to bodies (an offer, its
/// lapse: `activity::addressed`) loses that field alone, so nobody waits on an offer that is gone.
pub fn entry(e: &Effect, hidden: &impl Fn(Id) -> bool) -> Option<Effect> {
    let mut out = e.clone();
    let mut kept: Vec<Option<u64>> = Vec::new();
    let mut gone = false;
    if let Body::Changes(cs) = &mut out.body {
        let mut next = 0;
        cs.retain_mut(|c| {
            let stays = match &mut c.change {
                Change::Create { fields: f, .. } => {
                    *f = fields(f, hidden);
                    true
                }
                Change::Set { to, .. } => match without(to, hidden) {
                    Some(v) => {
                        *to = v;
                        true
                    }
                    None => false,
                },
                Change::Rows { rows, .. } => {
                    *rows = rows.iter().filter_map(|r| row(r, hidden)).collect();
                    true
                }
                _ => true,
            };
            kept.push(stays.then_some(next));
            next += u64::from(stays);
            gone |= !stays;
            stays
        });
    }
    if let Some(events) = &mut out.events {
        events.retain_mut(|ev| {
            let name = ev.name.as_str();
            let said = name == crate::speech::SAID;
            let addressed = crate::activity::addressed(name, &ev.fields).is_some();
            let about = |v: &Value| id_of(v).is_some_and(hidden);
            if !said && !addressed && ev.fields.values().any(about) {
                gone = true;
                return false;
            }
            ev.fields = if said {
                let list = |v: &Value| match without(v, hidden) {
                    // Left out when no one heard, as it is written.
                    Some(Value::Array(a)) if a.is_empty() => None,
                    kept => kept,
                };
                let kept = ev.fields.iter().filter_map(|(k, v)| match id_of(v) {
                    Some(_) => Some((*k, v.clone())),
                    None => Some((*k, list(v)?)),
                });
                kept.collect()
            } else {
                fields(&ev.fields, hidden)
            };
            // The changes it is about, by their places among those left.
            ev.changes = ev
                .changes
                .iter()
                .filter_map(|c| match kept.get(usize::try_from(*c).ok()?) {
                    Some(at) => *at,
                    None => Some(*c),
                })
                .collect();
            true
        });
    }
    if out.events.as_ref().is_some_and(Vec::is_empty) {
        out.events = None;
    }
    let empty = matches!(&out.body, Body::Changes(cs) if cs.is_empty()) && out.events.is_none();
    (!gone || !empty).then_some(out)
}

/// Each state field of a kind's `entry` by its number, with the audience it is told to: the `closed` section's for a
/// field that section names, else the field's own; none when none is written.
pub fn field_audiences(entry: &Json) -> Vec<(u64, Option<&Json>)> {
    let closed = entry.get("closed");
    let named = |field: &str| {
        let fields = closed.and_then(|c| c.get("fields")).and_then(Json::arr);
        fields.is_some_and(|f| f.iter().any(|v| v.str() == Some(field)))
    };
    let mut out = Vec::new();
    for (name, def) in entry.get("state").and_then(Json::obj).unwrap_or(&[]) {
        let Some(Json::Int(n)) = def.get("n") else {
            continue;
        };
        let Ok(n) = u64::try_from(*n) else { continue };
        let audience = match named(name) {
            true => closed.and_then(|c| c.get("audience")),
            false => def.get("audience"),
        };
        out.push((n, audience));
    }
    out
}

/// The numbers of the state fields of a kind's `entry` that are not everyone's ([`field_audiences`]): only a written
/// rule keeps, one that is not known among them; a field with no audience written is everyone's.
pub fn kept_fields(entry: &Json) -> std::collections::BTreeSet<u64> {
    // A rule written as its name alone is read as the rule of that name.
    let everyone =
        |a: &Json| a.str().or_else(|| a.get("rule").and_then(Json::str)) == Some("everyone");
    let all = field_audiences(entry).into_iter();
    all.filter(|(_, a)| a.is_some_and(|a| !everyone(a)))
        .map(|(n, _)| n)
        .collect()
}

/// Each field `e` writes, with its node, to `f`: a set's, a row change's, each of a create's, an arrival's creates
/// among them.
pub fn entry_writes(e: &Effect, f: &mut impl FnMut(Id, u64)) {
    let changes = match &e.body {
        Body::Changes(cs) => cs.as_slice(),
        Body::Transfer(TransferRec::Arrive { carried, .. }) => carried.as_slice(),
        _ => &[],
    };
    for c in changes {
        match &c.change {
            Change::Create { node, fields, .. } => fields.keys().for_each(|n| f(*node, *n)),
            Change::Set { node, field, .. } | Change::Rows { node, field, .. } => f(*node, *field),
            _ => {}
        }
    }
}

/// `e` as one is told it who is not told the fields `kept` says (a node and a field's number): a create goes without
/// them, a set or a row change of one goes whole, with the amount it moved (what an arrival carries is cut as an
/// entry's own changes are), and so does an event that explains only
/// changes that went. None when something went and nothing is left of the entry.
pub fn entry_unkept(e: &Effect, kept: &impl Fn(Id, u64) -> bool) -> Option<Effect> {
    let mut out = e.clone();
    let mut places: Vec<Option<u64>> = Vec::new();
    let mut gone = false;
    match &mut out.body {
        Body::Changes(cs) => {
            let mut next = 0;
            cs.retain_mut(|c| {
                let stays = match &mut c.change {
                    Change::Create { node, fields, .. } => {
                        fields.retain(|n, _| !kept(*node, *n));
                        true
                    }
                    Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
                        !kept(*node, *field)
                    }
                    _ => true,
                };
                places.push(stays.then_some(next));
                next += u64::from(stays);
                gone |= !stays;
                stays
            });
        }
        // What an arrival carries: no event of the entry numbers these, so none is counted over.
        Body::Transfer(TransferRec::Arrive { carried, .. }) => {
            carried.retain_mut(|c| match &mut c.change {
                Change::Create { node, fields, .. } => {
                    fields.retain(|n, _| !kept(*node, *n));
                    true
                }
                Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
                    !kept(*node, *field)
                }
                _ => true,
            });
        }
        _ => {}
    }
    if !gone {
        return Some(out);
    }
    if let Some(events) = &mut out.events {
        events.retain_mut(|ev| {
            let before = ev.changes.len();
            ev.changes = ev
                .changes
                .iter()
                .filter_map(|c| match places.get(usize::try_from(*c).ok()?) {
                    Some(at) => *at,
                    None => Some(*c),
                })
                .collect();
            before == 0 || !ev.changes.is_empty()
        });
    }
    if out.events.as_ref().is_some_and(Vec::is_empty) {
        out.events = None;
    }
    let empty = matches!(&out.body, Body::Changes(cs) if cs.is_empty()) && out.events.is_none();
    (!empty).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{Actor, Cause, ChangeRec, Envelope, Event, Rest};
    use crate::encode::Name;
    use crate::ids::Scope;
    use crate::world_model::Audience;

    fn id(n: u64) -> Id {
        Id::new(Scope([0x92; 16]), n).unwrap()
    }
    fn list(items: &[Value]) -> Value {
        Value::Array(items.to_vec())
    }
    /// Whether an id is the hidden one, 1.
    fn hidden(i: Id) -> bool {
        i == id(1)
    }

    #[test]
    /// #9226: each shape a field that names others has, without the hidden one; and what is left never names it.
    fn a_value_loses_what_it_names_by_its_shape() {
        let (gone, seen, n) = (id(1).to_value(), id(2).to_value(), Value::Uint(7));
        let member = |b: &Value| list(&[n.clone(), b.clone(), seen.clone()]);
        let hold = |b: &Value| Value::Map([(1, b.clone()), (2, n.clone())].into());
        let empty = || Some(list(&[]));
        let map = |k, v: Value| Value::Map([(k, v), (9, n.clone())].into());
        let cases = [
            ("it alone", gone.clone(), None),
            (
                "a thing with a number",
                list(&[gone.clone(), n.clone()]),
                None,
            ),
            (
                "one thing or none",
                list(std::slice::from_ref(&gone)),
                empty(),
            ),
            (
                "a list of ids",
                list(&[seen.clone(), gone.clone(), seen.clone()]),
                Some(list(&[seen.clone(), seen.clone()])),
            ),
            (
                "members",
                list(&[member(&seen), member(&gone)]),
                Some(list(&[member(&seen)])),
            ),
            (
                "pairs",
                list(&[
                    list(&[gone.clone(), seen.clone()]),
                    list(&[seen.clone(), Value::Uint(0)]),
                ]),
                Some(list(&[
                    list(&[Value::Uint(0), seen.clone()]),
                    list(&[seen.clone(), Value::Uint(0)]),
                ])),
            ),
            (
                "a version and its rows",
                list(&[
                    n.clone(),
                    list(&[list(&[member(&gone), n.clone()]), member(&seen)]),
                ]),
                Some(list(&[n.clone(), list(&[member(&seen)])])),
            ),
            (
                "holds, in a map of what is held",
                map(6, list(&[hold(&gone), hold(&seen)])),
                Some(map(6, list(&[hold(&seen)]))),
            ),
            ("a map of the hidden load", map(2, gone.clone()), None),
        ];
        for (what, v, want) in cases {
            assert!(names(&v, &hidden), "{what}");
            let left = without(&v, &hidden);
            assert_eq!(left, want, "{what}");
            assert!(!left.is_some_and(|l| names(&l, &hidden)), "{what}");
        }
        let open = list(&[member(&seen), list(&[Value::Uint(0), seen])]);
        assert_eq!(without(&open, &hidden), Some(open), "as it is");
    }

    fn event(name: &str, fields: Vec<(u64, Value)>, changes: Vec<u64>) -> Event {
        Event {
            name: Name::new(name).unwrap(),
            fields: fields.into_iter().collect(),
            changes,
            rest: Rest::new(),
        }
    }
    fn told(changes: Vec<(u64, Value)>, events: Vec<Event>) -> Effect {
        let set = |(field, to)| ChangeRec {
            change: Change::Set {
                node: id(5),
                field,
                to,
                by: None,
            },
            rest: Rest::new(),
        };
        Effect {
            envelope: Envelope {
                sequence: 1,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: id(5),
            },
            body: Body::Changes(changes.into_iter().map(set).collect()),
            events: (!events.is_empty()).then_some(events),
            rest: Rest::new(),
        }
    }

    #[test]
    /// #9226: an entry without it: a change that writes nothing else is gone and an event's changes are those left; an
    /// event about it is gone; a line said and an offer's lapse stay.
    fn an_entry_loses_what_its_values_and_events_name() {
        let (gone, seen) = (id(1).to_value(), id(2).to_value());
        let e = told(
            vec![(1, gone.clone()), (2, list(&[gone.clone(), seen.clone()]))],
            vec![
                event("eden:began", vec![(1, seen.clone())], vec![0, 1]),
                event(
                    "eden:left",
                    vec![(1, seen.clone()), (2, gone.clone())],
                    vec![],
                ),
            ],
        );
        let left = told(
            vec![(2, list(std::slice::from_ref(&seen)))],
            vec![event("eden:began", vec![(1, seen.clone())], vec![0])],
        );
        assert_eq!(entry(&e, &hidden), Some(left));
        let about = event("eden:left", vec![(1, gone.clone())], vec![]);
        assert_eq!(
            entry(&told(vec![(1, gone.clone())], vec![about]), &hidden),
            None
        );

        let line = |heard: Vec<Value>| {
            let to = (crate::speech::TO, gone.clone());
            let heard = (!heard.is_empty()).then(|| (3, list(&heard)));
            let mut f = vec![(2, Value::Uint(9)), to];
            f.extend(heard);
            told(vec![], vec![event(crate::speech::SAID, f, vec![])])
        };
        let both = line(vec![gone.clone(), seen.clone()]);
        assert_eq!(entry(&both, &hidden), Some(line(vec![seen.clone()])));
        assert_eq!(
            entry(&line(vec![gone.clone()]), &hidden),
            Some(line(vec![]))
        );
        let lapse = |f| {
            told(
                vec![],
                vec![event(crate::activity::OFFER_LAPSED, f, vec![])],
            )
        };
        let asked = (3, list(std::slice::from_ref(&seen)));
        assert_eq!(
            entry(&lapse(vec![(1, seen), (2, gone), asked.clone()]), &hidden),
            Some(lapse(vec![(1, id(2).to_value()), asked]))
        );
        let nothing = told(vec![], vec![]);
        assert_eq!(
            entry(&nothing, &hidden),
            Some(nothing),
            "one that says nothing"
        );
    }

    #[test]
    /// What an arrival carries is cut as an entry's own changes are: a create goes without a kept field, and a set
    /// or a row change of one goes whole; the rest stays.
    fn an_arrival_carries_no_kept_field() {
        let rec = |change| ChangeRec {
            change,
            rest: Rest::new(),
        };
        let set = |field| Change::Set {
            node: id(1),
            field,
            to: Value::Uint(7),
            by: None,
        };
        let rows = |field| Change::Rows {
            node: id(1),
            field,
            rows: Vec::new(),
            len: None,
        };
        let arrive = |carried: Vec<Change>| {
            let mut e = told(vec![], vec![]);
            e.body = Body::Transfer(TransferRec::Arrive {
                transfer: id(9),
                carried: carried.into_iter().map(rec).collect(),
            });
            e
        };
        let kept = |node: Id, field: u64| node == id(1) && field == 30;
        let e = arrive(vec![set(30), set(31), rows(30), rows(31)]);
        assert_eq!(
            entry_unkept(&e, &kept),
            Some(arrive(vec![set(31), rows(31)]))
        );
        let mut seen = Vec::new();
        entry_writes(&e, &mut |n, f| seen.push((n, f)));
        assert_eq!(seen.len(), 4, "each is asked about");
    }
}
