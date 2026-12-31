//! A thing at a size of its own (#11544, field 23, `tree::F_SCALE`): where its places and points are. An entry says them
//! for a thing as large as its kind. One made larger or smaller has them as far apart and as high as it is itself, so a
//! bench four times as large has its seat four times as high, and a hand reaches for a table's top where the top is.
//!
//! What a body is stays as it is: how far it reaches, from how far a place is boarded, and how much room it stands in
//! beside a thing. Several people in one place sit where the thing has them, so closer together on a smaller one. A stand
//! point keeps its distance from the thing's edge ([`beside`]): with a
//! larger table its hands would not reach the top else. Pure: an entry and a thing's fields in, places out.

use std::collections::BTreeMap;

use crate::encode::Value;
use crate::rules::json::Value as Json;
use crate::world_model::plain;

/// A thing as large as its kind, in parts per million.
pub const AS_ITS_KIND: u64 = 1_000_000;

/// The lengths of a place or a point that go with its thing's size: where it is, and where its hands and feet go.
const GO_ALONG: [&str; 4] = ["at_mm", "places_mm", "holds_mm", "grips_mm"];

/// By how much, in parts per million, the places `entry` gives a thing of `kind` with `fields` go by its size.
/// [`AS_ITS_KIND`] for one that goes by another kind's entry, whose places are its own already, for one drawn
/// by its outline, whose places are laid on that, and for one that lists none of the places its entry has (a balloon on
/// its course takes them as they are).
pub fn size_of(kind: &str, fields: &BTreeMap<u64, Value>, entry: &Json) -> u64 {
    let Some(Value::Uint(ppm)) = fields.get(&crate::tree::F_SCALE) else {
        return AS_ITS_KIND;
    };
    let lent = matches!(fields.get(&crate::tree::F_BORROWS), Some(Value::Text(e)) if plain(e.as_str()) != plain(kind));
    let drawn = fields.contains_key(&crate::select::F_OUTLINE);
    let has =
        matches!(fields.get(&crate::select::F_SLOTS), Some(Value::Array(rows)) if !rows.is_empty());
    let some = entry
        .get("slots")
        .and_then(Json::obj)
        .is_some_and(|s| !s.is_empty());
    if lent || drawn || (some && !has) {
        AS_ITS_KIND
    } else {
        *ppm
    }
}

/// Length `v` at `ppm` parts per million, to the nearest.
pub fn length(v: i64, ppm: u64) -> i64 {
    let by = i128::from(v) * i128::from(ppm);
    i64::try_from((by + 500_000 * by.signum()) / 1_000_000).unwrap_or(if v < 0 {
        i64::MIN
    } else {
        i64::MAX
    })
}

/// Length `v` of a stand point along one axis of a thing `across` wide there (0: unknown), at `ppm` parts per million:
/// beyond the thing's edge it stays as far from it as it was, over the thing it goes with it.
pub fn beside(v: i64, across: i64, ppm: u64) -> i64 {
    let half = across / 2;
    let past = v.saturating_abs() - half;
    if across <= 0 || past <= 0 {
        return length(v, ppm);
    }
    v.signum() * length(half, ppm).saturating_add(past)
}

/// `entry` with its places and points at `ppm` parts per million; `None` when they are where the entry has them.
pub fn at_size(entry: &Json, ppm: u64) -> Option<Json> {
    if ppm == AS_ITS_KIND {
        return None;
    }
    let mut out = entry.clone();
    let Json::Obj(sections) = &mut out else {
        return None;
    };
    let across = |axis: usize| match entry
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .and_then(Json::arr)
        .and_then(|b| b.get(axis))
    {
        Some(Json::Int(mm)) => i64::try_from(*mm).unwrap_or(0),
        _ => 0,
    };
    let across = [across(0), 0, across(2)];
    let stood_at = |name: &str, row: &Json| {
        let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        row.get("role").and_then(Json::str) == Some("stand")
            || slots
                .iter()
                .any(|(_, s)| s.get("stand").and_then(Json::str) == Some(name))
    };
    for (section, rows) in sections
        .iter_mut()
        .filter(|(k, _)| k == "slots" || k == "points")
    {
        let Json::Obj(rows) = rows else { continue };
        for (name, row) in rows {
            let stands = section == "points" && stood_at(name, row);
            let Json::Obj(fields) = row else { continue };
            for (_, v) in fields
                .iter_mut()
                .filter(|(k, _)| GO_ALONG.contains(&k.as_str()))
            {
                match v {
                    Json::Arr(at) if stands => {
                        for (v, across) in at.iter_mut().zip(across) {
                            whole(v, &|mm| beside(mm, across, ppm));
                        }
                    }
                    v => lengths(v, ppm),
                }
            }
        }
    }
    // The way its ride's seats go is the thing's own (#11661).
    if let Some((_, Json::Obj(ride))) = sections.iter_mut().find(|(k, _)| k == "ride")
        && let Some((_, way)) = ride.iter_mut().find(|(k, _)| k == "way_mm")
    {
        lengths(way, ppm);
    }
    Some(out)
}

/// Every length in `v`, a point or a row of points.
fn lengths(v: &mut Json, ppm: u64) {
    match v {
        Json::Arr(a) => a.iter_mut().for_each(|v| lengths(v, ppm)),
        v => whole(v, &|mm| length(mm, ppm)),
    }
}

/// Number `v` as `to` has it; left alone when it is none.
fn whole(v: &mut Json, to: &dyn Fn(i64) -> i64) {
    if let Json::Int(n) = v
        && let Ok(mm) = i64::try_from(*n)
    {
        *n = i128::from(to(mm));
    }
}
