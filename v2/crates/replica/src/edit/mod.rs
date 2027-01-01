//! A creator's edit (Engine v2 G1, #2746): the intent and its checks. An edit is a batch of place, move, set and
//! remove operations and the version it was planned against. It is checked here, off the clock thread, on a frozen
//! copy ([`check`]), and committed on one tick by `sim::edit` as generic effects (T6) under one cause, with the
//! creator as actor, through the same write as every act (`sim::commit::write`), or refused whole.
//!
//! - **Who:** the world's one creator, and nobody else (`edit.not-the-creator`).
//! - **Marks:** an owner or access mark (`who_may::F_OWNER`, `F_ACCESS`, #3700) reads as one (`edit.owner-malformed`),
//!   and a tint (`tint::F_TINT`, 0.134 R4) as rows of a part and a colour (`edit.tint-malformed`).
//!   How weathered a thing is (`weathered::F_WORN`, #11553) is two whole numbers (`edit.weathered-malformed`).
//!   What a thing is shown as (`kinds::defined::F_SHOWN_AS`, #11801) is a kind this world defines (`edit.shown-as`).
//! - **Mood:** the world's own colours, light, haze and fog (`mood`) read as those (`edit.mood-malformed`).
//! - **Roads:** how a way is driven (`road::F_ROAD`, #4932) reads as that (`edit.road-malformed`).
//! - **Shape:** each length of the boxes and surfaces it writes on a thing is at most 1 km, as in a kind's own shape
//!   (`edit.shape-too-large`, [`reach`], #10471). Those of what is drawn along a line or round an outline on the open
//!   ground may lie anywhere on it (#10541).
//! - **Size:** at most [`OPS_MOST`] operations asked for, [`OPS_WITH_PARTS_MOST`] with the parts the world adds
//!   (`edit.too-many-operations`), and [`NODES_MOST`] changed nodes, a removed subtree counted whole (`edit.too-many-nodes`).
//! - **Structure:** a placed kind is known by its full `namespace:name@hash` (`edit.kind-unknown`), and the parent's
//!   kind admits it in the slot named (`edit.child-not-admitted`), as T2 rule 5 says, or the entry the parent borrows
//!   (field 27) does in that slot (#9050); so does a move's new slot.
//! - **Planned against a version:** each node the batch moves, sets or removes (a removed node's subtree with it) must
//!   be unchanged since that version (its stamp no later), else `edit.stale`. Other nodes changing does not matter, so
//!   a busy world does not refuse every edit. A place's parent need only still be there.
//! - **Ids:** a placed node has a temporary name in the batch; the engine mints its id at commit, and the receipt maps
//!   each name to its id.
//!
//! A refusal names the failing operation by its place in the batch. Not here: overlap and support, the ground.
//! The safety rule (G2, #2761) is judged in `sim::edit::safety`; its failures' names and texts are here ([`Unsafe`]),
//! so a client reads the same names the world refuses by.
//!
//! - **Undo and redo** (G4, #2795) are batches like any other, committed by `sim::edit::undo`. Each names the batch it
//!   reverses by its cause, `Cause::Effect(first)`, where `first` is the sequence of that batch's first effect, with a
//!   creator acting ([`reverses`]).

pub mod cells;
pub mod claims;
pub mod kept;
pub mod openings;
pub mod reach;
pub mod wire;

use crate::apply::Replica;
use crate::effects::{Actor, Cause, Effect};
use crate::encode::{Name, Value, encoded_len};
use crate::ids::{Id, sha256};
use crate::kinds::{defined, own_moves, reactions};
use crate::pose::{Frame, Pose, Quat, Support, Vec3};
use crate::read::Read;
use crate::world_model::{Audience, End, Kind, plain, show, takes};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The most operations a batch may ask for: read from the intent ([`wire`]), before anything is added to it.
pub const OPS_MOST: usize = 256;
/// The most operations a batch may come to with what the world adds to it: a building's floors, rooms, doors and ways,
/// a part's joints.
pub const OPS_WITH_PARTS_MOST: usize = 2 * OPS_MOST;
/// The most nodes a batch may change.
pub const NODES_MOST: usize = 4096;

/// A node an operation names: one in the zone, or one placed earlier in the same batch, by its temporary name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ref {
    Node(Id),
    New(u64),
}

/// Where a node goes in its parent's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub slot: Option<u64>,
    pub position: Vec3,
    pub orientation: Quat,
    pub support: Support,
}

impl Spot {
    pub fn pose(&self, parent: Id) -> Pose {
        Pose {
            frame: Frame {
                node: parent,
                slot: self.slot,
            },
            position: self.position,
            orientation: self.orientation,
            support: self.support,
        }
    }
}

/// One operation of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// A new node, named `name` until the engine mints its id.
    Place {
        name: u64,
        kind: Name,
        parent: Ref,
        at: Spot,
        audience: Audience,
        fields: BTreeMap<u64, Value>,
    },
    /// A node to another spot in the same parent (a new parent is a crossing, T1).
    Move {
        node: Ref,
        at: Spot,
    },
    Set {
        node: Ref,
        field: u64,
        to: Value,
    },
    /// A node and its subtree.
    Remove {
        node: Ref,
    },
    /// A door leaf and its passage between two places. Geometry is in the owning building's axes, mm.
    Doorway {
        name: u64,
        door: Ref,
        from: Ref,
        to: Ref,
        at: [i64; 2],
        yaw: i64,
        width: i64,
        height: i64,
        wall: Ref,
        closed: Vec<Value>,
        open: Vec<Value>,
    },
    /// A link of type `ty` between two nodes that are there, owned by its `owner` end, with its row appended to the
    /// owner's `field` (`[link, ...row]`, as a doorway's or a stair's geometry is kept), and the door standing in it,
    /// if any, naming it in field 7 (#3728: an imported world's doorways and stairs). Nothing else changes: no wall is
    /// cut, so the geometry the link stands for is already there.
    Link {
        name: u64,
        ty: Name,
        ends: [Ref; 2],
        owner: End,
        field: u64,
        row: Vec<Value>,
        door: Option<Ref>,
        /// A bare link (racks: a creator's joint): the link alone, as a Soul's `part:put` makes its joints, with no row
        /// in any field (`field` and `row` are not read) and no door.
        bare: bool,
    },
    /// Rows into a node's array field (#3728: a creator's land edit sends only the terrain tiles it changes): each
    /// row replaces the row whose first two values are its own, or is added after the rest. The field holds rows
    /// already (an array of arrays of at least two values each); the result is a set of the whole field.
    Rows {
        node: Ref,
        field: u64,
        rows: Vec<Value>,
    },
    /// Rows out of a node's array field (#10541): each is named `[first, second, hash]`, by its first two values and by
    /// the hash of the whole row as it was put in ([`row_hash`]). Refused whole where one of them is not there so any
    /// more ([`ROWS_CHANGED`]). The rows that stay keep their order.
    RowsOut {
        node: Ref,
        field: u64,
        rows: Vec<Value>,
    },
    /// A link away together with its row in its owner's `field` (#11801), what [`Op::Link`] made: an opening of a wall that
    /// stands there. Never one alone, and never while a door hangs in it ([`openings`]).
    LinkOut {
        link: Id,
        field: u64,
    },
}

/// A row to be taken out ([`Op::RowsOut`]) is not in the field as it is named: somebody changed it since, or took it out.
pub const ROWS_CHANGED: &str = "edit.rows-changed";

/// The hash that names a whole row ([`Op::RowsOut`]): SHA-256 of its one encoding.
pub fn row_hash(row: &Value) -> Option<[u8; 32]> {
    crate::encode::encode(row).ok().map(|b| sha256(&b))
}

/// What a field is without some of its rows: how many of its first rows stand before the first one gone, and those that
/// stay after it, in their order.
pub type RowsLeft = (usize, Vec<Value>);

/// What the field `now` is without the rows that `out` names ([`Op::RowsOut`]); or why they do not go out of it: the
/// refusal's name and its words.
pub fn rows_out(now: Option<&Value>, out: &[Value]) -> Result<RowsLeft, (&'static str, String)> {
    let shape = || {
        let words = "a row is taken out by its first two values and the 32-byte hash of all of it, each once";
        ("edit.rows", words.to_owned())
    };
    let shown = |v: &Value| match v {
        Value::Bytes(b) => String::from_utf8_lossy(&b[..b.len().min(64)]).into_owned(),
        v => crate::tree::number(v).map_or("?".to_owned(), |n| n.to_string()),
    };
    let changed = |r: &[Value], what: &str| {
        let at = [shown(&r[0]), shown(&r[1])].join(", ");
        (ROWS_CHANGED, format!("the row ({at}) {what}"))
    };
    let mut names = BTreeMap::new();
    for r in out {
        let Value::Array(r) = r else {
            return Err(shape());
        };
        let [first, second, Value::Bytes(hash)] = &r[..] else {
            return Err(shape());
        };
        let key = Value::Array(vec![first.clone(), second.clone()]);
        let key = crate::encode::encode(&key).map_err(|_| shape())?;
        if hash.len() != 32 || names.insert(key, (r, hash)).is_some() {
            return Err(shape());
        }
    }
    let rows = match now {
        Some(Value::Array(rows)) => &rows[..],
        _ => &[],
    };
    let (mut first, mut rest) = (rows.len(), Vec::new());
    for (i, row) in rows.iter().enumerate() {
        let key = row_key(row).ok_or_else(shape)?;
        match names.remove(&key) {
            Some((_, hash)) if row_hash(row).is_some_and(|h| h[..] == hash[..]) => {
                first = first.min(i);
            }
            Some((r, _)) => return Err(changed(r, "is another by now than the one named")),
            None if first < i => rest.push(row.clone()),
            None => {}
        }
    }
    match names.first_key_value() {
        Some((_, (r, _))) => Err(changed(r, "is not there")),
        None => Ok((first, rest)),
    }
}

/// The field `now` as `left` has it ([`rows_out`]).
pub fn rows_left(now: Option<&Value>, (first, rest): &RowsLeft) -> Value {
    let rows = match now {
        Some(Value::Array(rows)) => &rows[..*first],
        _ => &[],
    };
    Value::Array(rows.iter().chain(rest).cloned().collect())
}

/// How many of its first rows the field `now` shares with `to`, and the rows of `to` after them: `now` cut to those and
/// the rest laid on again is `to`. None where it shares none, or a row of `to` is named twice.
pub fn rows_shared<'a>(now: &Value, to: &'a Value) -> Option<(usize, &'a [Value])> {
    let (Value::Array(now), Value::Array(to)) = (now, to) else {
        return None;
    };
    let same = now.iter().zip(to).take_while(|(a, b)| a == b).count();
    let mut keys = BTreeSet::new();
    let once = to
        .iter()
        .all(|r| row_key(r).is_some_and(|k| keys.insert(k)));
    (same > 0 && once).then(|| (same, &to[same..]))
}

/// The most encoded bytes that taking rows out of a field writes, leaving `to`: `alone` (as [`rows_size`] has it) those of
/// the rows after the first one gone, which are laid on again; else the whole field.
pub(crate) fn rows_out_size((first, rest): &RowsLeft, to: &Value, alone: bool) -> usize {
    match alone && *first > 0 {
        true => rest.iter().map(encoded_len).sum(),
        false => encoded_len(to),
    }
}

/// A list of rows that does not go into the field: the field is no array of rows, a row has fewer than two values,
/// or a row that must be there is not.
pub const ROWS_SHAPE: &str = "rows-not-in-field";

/// The encoded first two values of a whole row, the key it is found by.
fn row_key(r: &Value) -> Option<Vec<u8>> {
    match r {
        Value::Array(r) if r.len() >= 2 => {
            crate::encode::encode(&Value::Array(r[..2].to_vec())).ok()
        }
        _ => None,
    }
}

/// The key of a value in a row's place, and whether it is a cells row ([`cells`]) and not a whole one.
fn place_key(r: &Value) -> Result<(Vec<u8>, bool), &'static str> {
    if cells::in_place(r) {
        let [k0, k1] = cells::key(r)?;
        let k = crate::encode::encode(&Value::Array(vec![k0.clone(), k1.clone()]))
            .map_err(|_| cells::MALFORMED)?;
        return Ok((k, true));
    }
    row_key(r).map(|k| (k, false)).ok_or(ROWS_SHAPE)
}

/// `now` with `rows` put in, in the order written, each into the field as the rows before it left it: a whole row in
/// place of the row with its key, or after the last when `add` and none has it; a cells row ([`cells`]) applied to
/// the row it names, which must be there. A list that holds a cells row names each key once.
fn rows_put<'a>(
    now: Option<&'a Value>,
    rows: &'a [Value],
    add: bool,
) -> Result<Vec<Cow<'a, Value>>, &'static str> {
    let Some(Value::Array(now)) = now else {
        return Err(ROWS_SHAPE);
    };
    let mut out: Vec<Cow<'a, Value>> = now.iter().map(Cow::Borrowed).collect();
    let mut at = BTreeMap::new();
    for (i, r) in out.iter().enumerate() {
        at.insert(row_key(r).ok_or(ROWS_SHAPE)?, i);
    }
    let once = rows.iter().any(cells::in_place);
    let mut seen = BTreeSet::new();
    for r in rows {
        let (k, is_cells) = place_key(r)?;
        if once && !seen.insert(k.clone()) {
            return Err(cells::MALFORMED);
        }
        match at.get(&k) {
            Some(&i) if is_cells => {
                let Value::Array(row) = &*out[i] else {
                    return Err(ROWS_SHAPE);
                };
                out[i] = Cow::Owned(Value::Array(cells::apply(row, r)?));
            }
            Some(&i) => out[i] = Cow::Borrowed(r),
            None if add && !is_cells => {
                at.insert(k, out.len());
                out.push(Cow::Borrowed(r));
            }
            None => return Err(ROWS_SHAPE),
        }
    }
    Ok(out)
}

/// The field of these rows.
fn rows_whole(rows: Vec<Cow<'_, Value>>) -> Value {
    Value::Array(rows.into_iter().map(Cow::into_owned).collect())
}

/// The field `now` with `rows` merged in, as [`Op::Rows`] says, or why not by name: [`ROWS_SHAPE`] when `now` is not
/// an array of rows or a row has fewer than two values, and a cells row's own refusals ([`cells`], #8380).
pub fn rows_merged(now: Option<&Value>, rows: &[Value]) -> Result<Value, &'static str> {
    rows_put(now, rows, true).map(rows_whole)
}

/// [`rows_merged`], `None` for any refusal.
pub fn merged_rows(now: Option<&Value>, rows: &[Value]) -> Option<Value> {
    rows_merged(now, rows).ok()
}

/// The field `now` with each of `rows` in place of the row whose first two values are its own, as
/// [`crate::effects::Change::Rows`] applies them (#8380), a cells row ([`cells`]) applied to the row it names; or why
/// not by name: [`ROWS_SHAPE`] when `now` is not a field of rows, a row has fewer than two values, or a row names
/// none of `now`'s (a row added is a set of the whole field, as before), and a cells row's own refusals.
pub fn rows_replaced(now: Option<&Value>, rows: &[Value]) -> Result<Value, &'static str> {
    rows_put(now, rows, false).map(rows_whole)
}

/// The field `now` with `rows` as [`crate::effects::Change::Rows`] applies them: [`rows_replaced`], or with `len` each
/// row not there added after the last and the first `len` rows kept. Refused ([`ROWS_SHAPE`]) when fewer are left.
pub fn rows_applied(
    now: Option<&Value>,
    rows: &[Value],
    len: Option<u64>,
) -> Result<Value, &'static str> {
    rows_after(now, rows, len).map(rows_whole)
}

/// Whether [`rows_applied`] makes `to` of `now`, without making it.
pub(crate) fn rows_give(now: Option<&Value>, rows: &[Value], len: Option<u64>, to: &Value) -> bool {
    let made = rows_after(now, rows, len);
    let (Ok(made), Value::Array(to)) = (made, to) else {
        return false;
    };
    made.len() == to.len() && made.iter().zip(to).all(|(a, b)| **a == *b)
}

fn rows_after<'a>(
    now: Option<&'a Value>,
    rows: &'a [Value],
    len: Option<u64>,
) -> Result<Vec<Cow<'a, Value>>, &'static str> {
    let Some(len) = len else {
        return rows_put(now, rows, false);
    };
    let mut out = rows_put(now, rows, true)?;
    if len > out.len() as u64 {
        return Err(ROWS_SHAPE);
    }
    out.truncate(len as usize);
    Ok(out)
}

/// The rows, and the length when it changes, that [`rows_applied`] makes `to` of `now` from: [`changed_rows`], or for a
/// field that grew after its last row or lost its last ones, the rows that differ and those added. `None` when `to` is
/// not `now` changed so, or not at all; the change is then a set of the whole field.
pub fn changed_to(now: &Value, to: &Value) -> Option<(Vec<Value>, Option<u64>)> {
    let (Value::Array(a), Value::Array(b)) = (now, to) else {
        return None;
    };
    if a.len() == b.len() {
        return changed_rows(now, to).map(|rows| (rows, None));
    }
    let both = a.len().min(b.len());
    if both == 0 {
        return None;
    }
    let mut keys = BTreeSet::new();
    for r in a.iter().chain(&b[both..]) {
        if !keys.insert(row_key(r)?) {
            return None;
        }
    }
    let mut rows = Vec::new();
    for (was, is) in a.iter().zip(b) {
        if row_key(was) != row_key(is) {
            return None;
        }
        if was != is {
            rows.push(is.clone());
        }
    }
    rows.extend_from_slice(&b[both..]);
    Some((rows, Some(b.len() as u64)))
}

/// The two whole numbers that name a row.
pub fn row_at(r: &Value) -> Option<(i64, i64)> {
    use crate::tree::number;
    let at = |x: &Value, z: &Value| Some((number(x)?, number(z)?));
    match r {
        Value::Array(r) => at(r.first()?, r.get(1)?),
        r => cells::key(r).ok().and_then(|[x, z]| at(x, z)),
    }
}

/// The rows of a field that a rows change of no length wrote ([`crate::effects::Change::Rows`]), as they were (`was`)
/// and as they are (`now`), each a field of its own in the field's order: the rows `written` names by their first two
/// values. Every other row is the same in both, so what differs between these is what differs between the fields.
/// `None` when a row is named by anything but two whole numbers, or the fields are not rows of one length.
pub fn rows_written(now: &Value, was: &Value, written: &[&Value]) -> Option<(Value, Value)> {
    let (Value::Array(a), Value::Array(b)) = (now, was) else {
        return None;
    };
    let named: BTreeSet<(i64, i64)> = written.iter().map(|r| row_at(r)).collect::<Option<_>>()?;
    if a.len() != b.len() {
        return None;
    }
    let mut out = (Vec::new(), Vec::new());
    for (a, b) in a.iter().zip(b) {
        let (is, was) = (row_at(a)?, row_at(b)?);
        if is != was {
            return None;
        }
        if named.contains(&is) {
            out.0.push(a.clone());
            out.1.push(b.clone());
        }
    }
    Some((Value::Array(out.0), Value::Array(out.1)))
}

/// What puts back a field that rows changes alone wrote ([`crate::effects::Change::Rows`]): [`changed_to`] from the field
/// as it is (`now`) to the field as it was (`was`), comparing only the rows `written` names by their first two values.
/// Every other row both hold is the same in both. No rows and no length when nothing differs. `None` when it does not
/// say, and the caller compares the fields: rows not each named once by two whole numbers, or a field that is not the
/// other with rows after its last.
pub fn rows_undone(
    now: &Value,
    was: &Value,
    written: &[&Value],
) -> Option<(Vec<Value>, Option<u64>)> {
    let (Value::Array(a), Value::Array(b)) = (now, was) else {
        return None;
    };
    let named: BTreeSet<(i64, i64)> = written.iter().map(|r| row_at(r)).collect::<Option<_>>()?;
    let both = a.len().min(b.len());
    let mut keys = a.iter().map(row_at).collect::<Option<Vec<_>>>()?;
    let mut rows = Vec::new();
    for ((is, was), k) in a.iter().zip(b).zip(&keys) {
        if row_at(was)? != *k {
            return None;
        }
        if named.contains(k) && is != was {
            rows.push((is, was));
        }
    }
    for r in &b[both..] {
        keys.push(row_at(r)?);
    }
    keys.sort_unstable();
    if keys.windows(2).any(|two| two[0] == two[1]) {
        return None;
    }
    if a.len() == b.len() {
        let cells = |is: &Value, was: &Value| match (is, was) {
            (Value::Array(is), Value::Array(was)) if cells::writing() => cells::write(is, was),
            _ => None,
        };
        let rows = rows.into_iter();
        let back = rows.map(|(is, was)| cells(is, was).unwrap_or_else(|| was.clone()));
        return Some((back.collect(), None));
    }
    if both == 0 {
        return None;
    }
    let back = rows.into_iter().map(|(_, was)| was).chain(&b[both..]);
    Some((back.cloned().collect(), Some(b.len() as u64)))
}

/// What a rows change that cuts a field to its first `len` rows takes from it as it is `now` (#10541): how many rows it
/// has, those that `written` names among the first `len`, and all that come after them. The change leaves every other row
/// as it is, whatever became of it. `None` when a row is named by anything but two whole numbers, or it has no rows.
pub fn rows_cut(now: &Value, written: &[&Value], len: u64) -> Option<Value> {
    let Value::Array(all) = now else { return None };
    let named: BTreeSet<(i64, i64)> = written.iter().map(|r| row_at(r)).collect::<Option<_>>()?;
    let len = usize::try_from(len).ok()?.min(all.len());
    let mut out = vec![Value::Uint(all.len() as u64)];
    for r in &all[..len] {
        if named.contains(&row_at(r)?) {
            out.push(r.clone());
        }
    }
    out.extend_from_slice(&all[len..]);
    Some(Value::Array(out))
}

/// [`rows_replaced`], `None` for any refusal.
pub fn replaced_rows(now: Option<&Value>, rows: &[Value]) -> Option<Value> {
    rows_replaced(now, rows).ok()
}

/// The rows of `to` that differ from `now`'s, when `to` is `now` with only those rows replaced
/// ([`replaced_rows`] gives `to` back from them): both fields of rows of one length, row for row the same first two
/// values, each pair once. `None` otherwise, or when no row differs; the change is then a set of the whole field.
/// Where this process writes cells rows ([`cells::writing`], off unless turned on), a row is its cells row when
/// that is smaller ([`changed_rows_as`]).
pub fn changed_rows(now: &Value, to: &Value) -> Option<Vec<Value>> {
    changed_rows_as(now, to, cells::writing())
}

/// [`changed_rows`], with cells rows written or not as `write` says, whatever the process's switch.
pub fn changed_rows_as(now: &Value, to: &Value, write: bool) -> Option<Vec<Value>> {
    let (Value::Array(now), Value::Array(to)) = (now, to) else {
        return None;
    };
    if now.len() != to.len() {
        return None;
    }
    let mut keys = BTreeSet::new();
    let mut out = Vec::new();
    for (a, b) in now.iter().zip(to) {
        let (Value::Array(a), Value::Array(b)) = (a, b) else {
            return None;
        };
        if a.len() < 2 || b.len() < 2 || a[..2] != b[..2] {
            return None;
        }
        if !keys.insert(crate::encode::encode(&Value::Array(a[..2].to_vec())).ok()?) {
            return None;
        }
        if a != b {
            out.push(
                write
                    .then(|| cells::write(a, b))
                    .flatten()
                    .unwrap_or_else(|| Value::Array(b.clone())),
            );
        }
    }
    (!out.is_empty()).then_some(out)
}

/// What a rows operation ([`Op::Rows`]) changes of the field `now`, without making the field anew: the rows, and the
/// length when it adds some, that [`changed_to`] gives of `now` and what [`rows_merged`] makes of it; no rows when that
/// is `now` itself. `None` when it does not say, and the caller makes the field: rows to be refused, rows for a field
/// that holds none, or a field whose rows are not each named once by two whole numbers.
pub fn rows_changed(now: &Value, rows: &[Value]) -> Option<(Vec<Value>, Option<u64>)> {
    rows_changed_as(now, rows, cells::writing())
}

/// [`rows_changed`], with cells rows written or not as `write` says, whatever the process's switch.
fn rows_changed_as(now: &Value, rows: &[Value], write: bool) -> Option<(Vec<Value>, Option<u64>)> {
    use crate::tree::number;
    let Value::Array(now) = now else {
        return None;
    };
    let named = |x: &Value, z: &Value| Some((number(x)?, number(z)?));
    let of = |r: &Value| match r {
        Value::Array(r) if r.len() >= 2 => named(&r[0], &r[1]),
        _ => None,
    };
    let keys: Vec<(i64, i64)> = rows
        .iter()
        .map(|r| match cells::in_place(r) {
            true => cells::key(r).ok().and_then(|[x, z]| named(x, z)),
            false => of(r),
        })
        .collect::<Option<_>>()?;
    let mut at: BTreeMap<(i64, i64), Option<usize>> = keys.iter().map(|k| (*k, None)).collect();
    // A list that holds a cells row names each key once.
    if at.len() < keys.len() && rows.iter().any(cells::in_place) {
        return None;
    }
    let mut all = Vec::with_capacity(now.len());
    for (i, r) in now.iter().enumerate() {
        let k = of(r)?;
        if let Some(there) = at.get_mut(&k) {
            *there = Some(i);
        }
        all.push(k);
    }
    all.sort_unstable();
    if all.windows(2).any(|two| two[0] == two[1]) {
        return None;
    }
    // The rows it leaves, by their place in the field: one the field does not hold goes after its last.
    let mut to: BTreeMap<usize, Value> = BTreeMap::new();
    let mut len = now.len();
    for (r, k) in rows.iter().zip(&keys) {
        let there = at.get_mut(k)?;
        let i = *there.get_or_insert_with(|| {
            len += 1;
            len - 1
        });
        let is = match (cells::in_place(r), now.get(i)) {
            (true, Some(Value::Array(was))) => Value::Array(cells::apply(was, r).ok()?),
            // A cells row of a row the field does not hold is refused.
            (true, _) => return None,
            _ => r.clone(),
        };
        to.insert(i, is);
    }
    let grew = len > now.len();
    if grew && now.is_empty() {
        return None;
    }
    let differ = to.into_iter().filter(|(i, is)| now.get(*i) != Some(is));
    let rows = differ
        .map(|(i, is)| match (now.get(i), &is) {
            // With a length, the rows are written whole ([`changed_to`]).
            (Some(Value::Array(a)), Value::Array(b)) if write && !grew => {
                cells::write(a, b).unwrap_or(is)
            }
            _ => is,
        })
        .collect();
    Some((rows, grew.then_some(len as u64)))
}

/// The most values a link's row carries.
pub const LINK_ROW_MOST: usize = 16;

/// The most encoded bytes a batch may write into fields, all together (`edit.too-large` above it): a set its whole
/// field, a rows operation what [`rows_size`] says. One log record holds 64 MB (`sim::log::record::MAX_RECORD`); this
/// keeps a batch's part well under it, with room for the rest of its tick.
pub const WRITTEN_MOST: usize = 16 << 20;

/// The most encoded bytes that `rows` write into a field, making it `to`: the whole field, as a set does; or `alone`,
/// those rows as they then stand, so a small edit of a large ground is a small one. Alone only where the field stands
/// in blocks before and after ([`crate::tree::Tree::keeps_in_blocks`]) and nothing in the batch wrote it before: what
/// the world keeps of it is then bounded by its blocks, and every write of a field holds the one before it until the
/// batch is in, so a second write counts whole.
pub(crate) fn rows_size(rows: &[Value], to: &Value, alone: bool) -> usize {
    let Value::Array(made) = to else {
        return encoded_len(to);
    };
    if !alone {
        return encoded_len(to);
    }
    let sent: BTreeSet<Vec<u8>> = rows
        .iter()
        .filter_map(|r| place_key(r).ok().map(|(k, _)| k))
        .collect();
    made.iter()
        .filter(|r| row_key(r).is_some_and(|k| sent.contains(&k)))
        .map(encoded_len)
        .sum()
}

/// `written` and `more` bytes together, or `edit.too-large` over [`WRITTEN_MOST`].
pub(crate) fn write_size(
    here: Option<usize>,
    written: usize,
    more: usize,
) -> Result<usize, Refused> {
    let total = more.saturating_add(written);
    if total > WRITTEN_MOST {
        return refuse(
            here,
            "edit.too-large",
            format!("the fields this batch sets come to {total} bytes, over {WRITTEN_MOST}"),
        );
    }
    Ok(total)
}

/// An edit intent: who sends it, its id (the cause of every effect it commits), the version of the zone it was planned
/// against, and its operations in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub intent: Id,
    pub actor: Actor,
    pub planned: u64,
    pub ops: Vec<Op>,
    /// The build claim it is sent under, by id (#3701, [`claims`]); none for the lead's own edits.
    pub claim: Option<Name>,
}

/// What an edit is checked against: the world's one creator, and the kinds it pins by full name.
#[derive(Clone, Debug)]
pub struct World {
    pub creator: Id,
    pub kinds: BTreeMap<String, Kind>,
}

/// A refused edit: the operation that failed, by its place in the batch (none for one about the whole batch), the
/// refusal's name and what it found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub op: Option<usize>,
    pub name: &'static str,
    pub detail: String,
}

/// What an edit is told besides, when it names a slot `slot` that the world's own list of the parent's kind `of` has not:
/// a world keeps the kinds of its facts with the slots they were made with, whatever a release adds to their entries, and
/// a Soul's put goes by the entry. Nothing for a slot the list has: what that takes is the reason.
pub(crate) fn not_a_slot(of: &crate::world_model::Kind, slot: u64) -> String {
    if of.slots.contains_key(&slot) {
        return String::new();
    }
    let has: Vec<String> = of.slots.keys().take(5).map(u64::to_string).collect();
    let (has, next) = match has.is_empty() {
        true => ("none".to_owned(), "name none"),
        false => (has.join(", "), "name one it has"),
    };
    format!(
        ": this world's list of its slots has no {slot} (it has {has}); next: {next}; a Soul can put a thing \
         into one that a release added"
    )
}

fn refuse<T>(
    op: Option<usize>,
    name: &'static str,
    detail: impl Into<String>,
) -> Result<T, Refused> {
    Err(Refused {
        op,
        name,
        detail: detail.into(),
    })
}

/// An edit that passed its checks on a copy, with what the clock thread confirms at commit: for each operation, the
/// nodes whose stamps must be no later than the planned version, and what must still be there: a place's parent, the
/// definition of the kind a thing is shown as.
#[derive(Clone, Debug)]
pub struct Checked {
    pub edit: Edit,
    pub reads: Vec<(usize, Id)>,
    pub parents: Vec<(usize, Id)>,
    /// Wall fields prepared off-clock, indexed by the operation that installs them.
    pub geometry: BTreeMap<usize, DoorGeometry>,
    /// Given for an edit that brings things in as they stood in another world (#11065); none for any other.
    pub stood: Option<Stood>,
    /// What it puts through other things on purpose (#11654); none of one whose sender may not say so.
    pub through: Option<Through>,
    /// The things that lie in a water and that the world itself moves with it (#12300): ground that is raised or lowered
    /// under one does not carry it.
    pub afloat: BTreeSet<Id>,
}

/// What an edit of the world's own creator puts through other things on purpose ([`wire::THROUGH`], #11654): these of its
/// first `sent` operations, by their places in the batch. The rest the world has added to what was sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Through {
    pub ops: BTreeSet<u64>,
    pub sent: u64,
}

/// The things of a file that stand in this world already, as runs of ids (`[first, how many]`): an edit that brings in
/// the next of them may stand those through these, for so they stood ([`wire::STOOD`], #11065).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stood(pub Vec<(Id, u64)>);

impl Stood {
    /// Whether `id` is one of them.
    pub fn holds(&self, id: Id) -> bool {
        self.0.iter().any(|(first, n)| {
            first.scope() == id.scope()
                && (id.counter().checked_sub(first.counter())).is_some_and(|k| k < *n)
        })
    }
}

impl Checked {
    /// This edit as it stood in another world, given what `stood` says is here of it: only the world's own `creator` may
    /// say so of an edit. A helper under a claim, an operator of the site and a Soul are refused by name.
    pub fn with_stood(self, stood: Option<Stood>, creator: Id) -> Result<Checked, Refused> {
        if stood.is_some() && !self.by_its_own(creator) {
            return refuse(
                None,
                "edit.not-as-it-stood",
                "only the world's own creator brings things in as they stood; next: send it without that",
            );
        }
        Ok(Checked { stood, ..self })
    }

    /// This edit with what it puts through other things on purpose: only the world's own `creator` may say so of an edit,
    /// as in [`Checked::with_stood`].
    pub fn with_through(self, through: Through, creator: Id) -> Result<Checked, Refused> {
        let own = self.by_its_own(creator);
        if !own && !through.ops.is_empty() {
            return refuse(
                None,
                "edit.not-through",
                "only the world's own creator puts a thing through others on purpose; next: send it without that",
            );
        }
        let through = own.then_some(through);
        Ok(Checked { through, ..self })
    }

    /// Whether it is the world's own `creator`'s, and not a helper's under a claim or an operator's of the site.
    fn by_its_own(&self, creator: Id) -> bool {
        let e = &self.edit;
        e.actor == Actor::Creator(creator) && e.claim.is_none() && !crate::operator::acts(e.actor)
    }
}

#[derive(Clone, Debug)]
pub struct DoorGeometry {
    pub wall: Ref,
    pub solids: Value,
}

/// A doorway leaf's owned wall patch: [wall id, closed rows, open rows].
pub const DOOR_GEOMETRY: u64 = 100;
const SOLIDS: u64 = 12;
const GEOMETRY_MOST: usize = 64;
type OwnedDoor = (Ref, Vec<Value>, Vec<Value>, [Ref; 2]);

/// Only exact, unique authored rows are replaced; unrelated wall geometry is retained. Runs off-clock.
pub fn doorway_solids(
    current: &Value,
    before: &[Value],
    after: &[Value],
) -> Result<Value, &'static str> {
    let valid = |rows: &[Value]| {
        rows.len() <= GEOMETRY_MOST
            && rows.iter().all(|row| {
                matches!(row, Value::Array(row) if row.len() == 9 && row.iter().all(|n| match n {
                    Value::Uint(n) => *n <= (i64::MAX / 1000) as u64,
                    Value::Nint(n) => *n < (i64::MAX / 1000) as u64,
                    _ => false,
                }))
            })
    };
    if before.is_empty() || after.is_empty() || before == after || !valid(before) || !valid(after) {
        return Err("edit.doorway-geometry");
    }
    let Value::Array(current) = current else {
        return Err("edit.doorway-geometry");
    };
    let unique = |rows: &[Value]| {
        rows.iter()
            .enumerate()
            .all(|(i, row)| !rows[..i].contains(row))
    };
    if !unique(before)
        || !unique(after)
        || before
            .iter()
            .any(|row| current.iter().filter(|r| *r == row).count() != 1)
    {
        return Err("edit.doorway-wall-changed");
    }
    let mut result: Vec<_> = current
        .iter()
        .filter(|row| !before.contains(row))
        .cloned()
        .collect();
    if after.iter().any(|row| result.contains(row)) {
        return Err("edit.doorway-wall-changed");
    }
    result.extend_from_slice(after);
    Ok(Value::Array(result))
}

/// A placed node as the check tracks it through the batch.
struct New {
    kind: String,
    parent: Ref,
}

/// Refused `kind.too-many`: with what `ops` place, more things of the world would look at what is near them than it runs
/// ([`reactions::NEAR_MOST`]). `new`: the kinds this batch defines.
fn not_too_many_look<'a>(
    tree: &crate::tree::Tree,
    new: impl Iterator<Item = (&'a str, &'a crate::rules::json::Value)>,
    ops: &[Op],
) -> Result<(), Refused> {
    if !ops.iter().any(|op| matches!(op, Op::Place { .. })) {
        return Ok(());
    }
    let mut look: BTreeSet<String> = new
        .filter(|(_, e)| reactions::looks_near(e))
        .map(|(full, _)| full.to_owned())
        .collect();
    for (_, full, bytes) in defined::nodes(tree) {
        if defined::stored(&full, &bytes).is_some_and(|d| reactions::looks_near(&d.entry)) {
            look.insert(full);
        }
    }
    let looks = |op: &Op| matches!(op, Op::Place { kind, .. } if look.contains(kind.as_str()));
    let Some(first) = ops.iter().position(looks) else {
        return Ok(());
    };
    let mut there = ops.iter().filter(|op| looks(op)).count();
    let mut open = vec![tree.root()];
    while let Some(h) = open.pop() {
        let of_it = |n: &crate::tree::NodeRef<'_>| look.contains(n.kind().as_str());
        there += usize::from(tree.node(h).as_ref().is_some_and(of_it));
        open.extend(tree.children(h).unwrap_or(&[]));
    }
    if there <= reactions::NEAR_MOST {
        return Ok(());
    }
    refuse(
        Some(first),
        "kind.too-many",
        format!(
            "{there} things that look at who is near them; a world has {} at most",
            reactions::NEAR_MOST
        ),
    )
}

/// What hangs in each link of the tree: the doors whose field 7 names it (#11801).
fn hung_in(tree: &crate::tree::Tree) -> BTreeMap<Id, Vec<Id>> {
    let mut hung: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    let mut open = vec![tree.root()];
    while let Some(h) = open.pop() {
        if let Some(n) = tree.node(h)
            && let Some(Ok(link)) = n
                .fields()
                .get(&openings::F_HANGS)
                .map(crate::effects::read_id)
        {
            hung.entry(link).or_default().push(n.id());
        }
        open.extend(tree.children(h).unwrap_or(&[]));
    }
    hung
}

/// What hangs in `link` as a batch leaves it: of those that did (`hung`) and those whose field 7 it wrote (`fields`), one
/// that it does not take away (`gone`).
pub(crate) fn hanging(
    hung: &BTreeMap<Id, Vec<Id>>,
    fields: &BTreeMap<(Ref, u64), Value>,
    gone: &BTreeSet<Ref>,
    link: Id,
) -> Option<Ref> {
    let names = |v: &Value| crate::effects::read_id(v).is_ok_and(|l| l == link);
    let did = hung
        .get(&link)
        .into_iter()
        .flatten()
        .map(|id| Ref::Node(*id));
    let still = did.filter(|r| fields.get(&(*r, openings::F_HANGS)).is_none_or(names));
    let new = fields
        .iter()
        .filter(|((_, f), v)| *f == openings::F_HANGS && names(v));
    let mut all = still.chain(new.map(|((r, _), _)| *r));
    all.find(|r| !gone.contains(r))
}

/// Checks `edit` on `copy` (see the module's notes). Runs off the clock thread.
pub fn check(mut edit: Edit, copy: &Replica, world: &World) -> Result<Checked, Refused> {
    if !claims::admits(&edit, copy, world.creator) {
        return refuse(
            None,
            "edit.not-the-creator",
            "only the world's creator edits it, or a claim's helper under that claim",
        );
    }
    if edit.ops.len() > OPS_WITH_PARTS_MOST {
        return refuse(
            None,
            "edit.too-many-operations",
            format!(
                "{} operations with their parts, over {OPS_WITH_PARTS_MOST}",
                edit.ops.len()
            ),
        );
    }
    let tree = copy.tree();
    // Every kind the world has: its boot kinds and the creator's own, by the one loader (#3697); and the definitions
    // this batch makes, checked and made canonical before anything else.
    let mut kinds = world.kinds.clone();
    kinds.extend(defined::kinds_in(tree));
    let made = define(&mut edit, copy, world)?;
    let mut defined_names: BTreeSet<String> = defined::nodes(tree)
        .into_iter()
        .map(|(_, full, _)| full)
        .collect();
    for (full, k, _, _) in made.values() {
        kinds.insert(full.clone(), k.clone());
        defined_names.insert(full.clone());
    }
    // Each new definition's forms create only kinds the world has, into slots that admit them, and fire no ring of
    // timers every tick (`kind.effects`): one record never makes every run fail (#3697 review).
    // A thing of a creator's kind stands as its kind's bounds say (#3697): its solids, unless the batch gives its own,
    // so walkers go round it and the safety rule (G2) judges what it would bury, as a boot thing's. One laid along a
    // line or over an outline has none (#6732): its node stands at the ground's middle, and so would its box.
    let mut shapes = defined::solids_in(tree);
    shapes.extend(
        made.values()
            .filter_map(|(full, _, s, _)| Some((full.clone(), s.clone()?))),
    );
    // Of the kinds the world has rules of, those it only knows (#11113) are none it can make yet.
    let makes: BTreeMap<String, Kind> = if made.is_empty() {
        BTreeMap::new()
    } else {
        let pins = copy.header().kinds.iter().map(Name::as_str);
        let names = pins.chain(defined_names.iter().map(String::as_str));
        names
            .filter_map(|n| Some((n.to_owned(), kinds.get(n)?.clone())))
            .collect()
    };
    for (i, (_, k, _, entry)) in &made {
        defined::effects_checked(entry, k, &makes, &shapes).map_err(|(name, detail)| Refused {
            op: Some(*i),
            name,
            detail,
        })?;
    }
    // Nor do its reactions and those of the kinds there set each other off without end (#2853).
    if made
        .values()
        .any(|(_, _, _, e)| e.get(reactions::SECTION).is_some())
    {
        let there = defined::nodes(tree);
        let there = there.iter().filter_map(|(_, full, bytes)| {
            let d = defined::stored(full, bytes)?;
            d.entry.get(reactions::SECTION)?;
            Some((full.clone(), d.entry.clone()))
        });
        let new = made
            .values()
            .map(|(full, _, _, e)| (full.clone(), e.clone()));
        let all: Vec<(String, crate::rules::json::Value)> = there.chain(new).collect();
        let all: Vec<_> = all.iter().map(|(full, e)| (full.as_str(), e)).collect();
        for (i, (full, ..)) in &made {
            reactions::no_ring(&all, full).map_err(|(name, detail)| Refused {
                op: Some(*i),
                name,
                detail,
            })?;
        }
    }
    let new = made.values().map(|(full, _, _, e)| (full.as_str(), e));
    not_too_many_look(tree, new, &edit.ops)?;
    for op in &mut edit.ops {
        if let Op::Place { kind, fields, .. } = op
            && !reach::DRAWN.iter().any(|f| fields.contains_key(f))
            && let Some(s) = shapes.get(kind.as_str())
        {
            fields.entry(SOLIDS).or_insert_with(|| s.clone());
        }
    }
    let pinned = |k: &Name| {
        copy.header().kinds.contains(k)
            || defined::is_definition(k.as_str())
            || defined_names.contains(k.as_str())
    };
    // #11801: what a thing may be shown as: a kind this world defines, one this batch makes included.
    let shows = |field: u64, v: &Value| {
        let named = |n: &str| defined_names.iter().any(|f| f != n && plain(f) == n);
        field != defined::F_SHOWN_AS
            || *v == Value::Uint(0)
            || defined::shown_as(Some(v)).is_some_and(named)
    };
    // The definitions that kind has in this world: one of them must still be there at the commit.
    let shown_by = |field: u64, v: &Value| -> Option<Id> {
        let name = defined::shown_as(Some(v)).filter(|_| field == defined::F_SHOWN_AS)?;
        let mut all = defined::nodes(tree).into_iter();
        all.rfind(|(_, full, _)| plain(full) == name)
            .map(|(id, _, _)| id)
    };
    let mut definitions_gone: Vec<(usize, String)> = Vec::new();
    let mut new: BTreeMap<u64, New> = BTreeMap::new();
    let mut links = BTreeSet::new();
    let mut doorways = BTreeSet::new();
    let mut gone: BTreeSet<Ref> = BTreeSet::new();
    let mut changed: BTreeSet<Ref> = BTreeSet::new();
    let mut reads = Vec::new();
    let mut parents = Vec::new();
    let mut geometry = BTreeMap::new();
    let mut fields: BTreeMap<(Ref, u64), Value> = BTreeMap::new();
    let mut owned: BTreeMap<Ref, OwnedDoor> = BTreeMap::new();
    let mut written = 0usize;
    // #11801: the links the batch takes away, what it moves, whose openings it writes, and which get a new one first.
    let mut links_gone: BTreeSet<Id> = BTreeSet::new();
    let mut moves: BTreeSet<Ref> = BTreeSet::new();
    let mut opens: BTreeMap<Id, usize> = BTreeMap::new();
    let mut linked: BTreeSet<Ref> = BTreeSet::new();
    let hung: std::cell::OnceCell<BTreeMap<Id, Vec<Id>>> = std::cell::OnceCell::new();
    for (i, op) in edit.ops.iter().enumerate() {
        let here = Some(i);
        // The kind of a node the batch names, and its parent, as the batch has left it so far.
        let named = |r: Ref| -> Result<(String, Option<Ref>), Refused> {
            if gone.contains(&r) {
                return refuse(
                    here,
                    "edit.node-missing",
                    format!("{} is removed earlier in the batch", ref_text(r)),
                );
            }
            match r {
                Ref::New(n) => new
                    .get(&n)
                    .map(|x| (x.kind.clone(), Some(x.parent)))
                    .map_or_else(
                        || refuse(here, "edit.name-unknown", format!("no place names {n}")),
                        Ok,
                    ),
                Ref::Node(id) => {
                    let h = tree.handle(id);
                    match h.and_then(|h| tree.node(h)) {
                        Some(n) => Ok((n.kind().as_str().to_owned(), n.parent().map(Ref::Node))),
                        None => refuse(
                            here,
                            "edit.node-missing",
                            format!("{} is not here", show(id)),
                        ),
                    }
                }
            }
        };
        let value = |node: Ref, field: u64| {
            fields.get(&(node, field)).cloned().or_else(|| match node {
                Ref::Node(id) => tree
                    .handle(id)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.fields().get(&field).cloned()),
                Ref::New(_) => None,
            })
        };
        // #10541: whether a node is drawn along a line or round an outline; and whether `field` of a node of kind `kind` in
        // `parent` is measured by its lengths alone: the boxes of what is so drawn on the ground, which lie in the ground's
        // frame whatever the thing's own place is, and the surfaces of its floors, which follow that place (as
        // `sim::ground::scene` reads both). Such a thing stands at the ground's middle as a rule, so its floors lie far out too.
        let drawn = |of: Ref| reach::DRAWN.iter().any(|&f| value(of, f).is_some());
        let laid = |field: u64, kind: &str, parent: Option<Ref>, itself: &dyn Fn() -> bool| {
            let on_ground = |of: Option<Ref>| {
                of.and_then(|of| named(of).ok())
                    .is_some_and(|(k, _)| crate::arrival::is_ground(&k))
            };
            let floor = plain(kind) == crate::kinds::ways::FLOOR;
            reach::has_shape(field)
                && (on_ground(parent) && itself()
                    || parent.filter(|_| floor).is_some_and(|of| {
                        on_ground(named(of).ok().and_then(|(_, up)| up)) && drawn(of)
                    }))
        };
        // A place's outline and line as the batch has left them (#5006).
        let place_fields = |node: Ref| -> BTreeMap<u64, Value> {
            crate::arrival::READS
                .iter()
                .filter_map(|&f| Some((f, value(node, f)?)))
                .collect()
        };
        let wall_of = |wall: Ref, ends: [Ref; 2]| -> Result<(), Refused> {
            let (kind, _) = named(wall)?;
            if !copy.header().kinds.iter().any(|k| k.as_str() == kind)
                || kinds.get(&kind).is_none_or(|k| k.owner != "thing")
            {
                return refuse(
                    here,
                    "edit.doorway-geometry",
                    "the wall is an exact pinned thing in this world",
                );
            }
            for mut end in ends {
                let mut contained = false;
                for _ in 0..64 {
                    if end == wall {
                        contained = true;
                        break;
                    }
                    let (_, parent) = named(end)?;
                    let Some(parent) = parent else { break };
                    end = parent;
                }
                if !contained {
                    return refuse(
                        here,
                        "edit.doorway-geometry",
                        "both places belong to the authored wall's building",
                    );
                }
            }
            Ok(())
        };
        // Names the parent and the child it judged (#7581): an id, or a name the edit places.
        let admits = |(parent, at): (&str, Ref),
                      (child, of): (&str, Ref),
                      slot: Option<u64>|
         -> Result<(), Refused> {
            let (Some(pk), Some(ck)) = (kinds.get(parent), kinds.get(child)) else {
                return refuse(here, "edit.kind-unknown", format!("{parent} or {child}"));
            };
            let list = match slot {
                Some(s) => pk.slots.get(&s),
                None => Some(&pk.children),
            };
            // #9050: a slot the parent borrows (field 27, as the batch has left it) takes what the borrowed entry's slot
            // lists, as the world's write and commit judge it; the client's `editCheck` judges by the same rule.
            let lent = || {
                let (Some(s), Some(Value::Text(entry))) = (slot, value(at, crate::tree::F_BORROWS))
                else {
                    return false;
                };
                crate::tree::lent_takes(&kinds, entry.as_str(), s, child, &ck.owner)
            };
            if list.is_some_and(|l| takes(l, plain(child), &ck.owner)) || lent() {
                Ok(())
            } else {
                refuse(
                    here,
                    "edit.child-not-admitted",
                    format!(
                        "{} ({}) does not admit {} ({}) (slot {slot:?}){}",
                        plain(parent),
                        ref_text(at),
                        plain(child),
                        ref_text(of),
                        slot.map_or(String::new(), |s| not_a_slot(pk, s))
                    ),
                )
            }
        };
        match op {
            Op::Place {
                name,
                kind,
                parent,
                at,
                fields: initial_fields,
                ..
            } => {
                if initial_fields.contains_key(&DOOR_GEOMETRY) {
                    return refuse(
                        here,
                        "edit.doorway-geometry",
                        "owned geometry is written only by the doorway operation",
                    );
                }
                if let Some((code, words)) = initial_fields
                    .keys()
                    .find_map(|&f| crate::fields::world_only(f))
                {
                    return refuse(here, code, words);
                }
                let k = kind.as_str();
                // A kind defined later in the batch is not yet pinned here.
                let later = made.range(i..).any(|(_, (full, ..))| full == k);
                if !kinds.contains_key(k) || !pinned(kind) || later {
                    return refuse(
                        here,
                        "edit.kind-unknown",
                        format!("{k} is not pinned by this world"),
                    );
                }
                if new.contains_key(name) || links.contains(name) {
                    return refuse(here, "edit.name-twice", format!("{name} is placed twice"));
                }
                let (pk, _) = named(*parent)?;
                // A definition sits at the root, which `define` checked; nothing else admits one.
                if !defined::is_definition(k) {
                    admits((&pk, *parent), (k, Ref::New(*name)), at.slot)?;
                }
                for (f, v) in initial_fields {
                    if let Err(why) = crate::who_may::check_mark(*f, v) {
                        return refuse(here, "edit.owner-malformed", why);
                    }
                    if let Err(why) = crate::tint::check(*f, v) {
                        return refuse(here, "edit.tint-malformed", why);
                    }
                    if let Err(why) = crate::weathered::check(*f, v) {
                        return refuse(here, "edit.weathered-malformed", why);
                    }
                    if !shows(*f, v) {
                        return refuse(here, "edit.shown-as", defined::SHOWN_AS_MEANT);
                    }
                    parents.extend(shown_by(*f, v).map(|id| (i, id)));
                    if let Err(why) = crate::road::check(*f, v) {
                        return refuse(here, "edit.road-malformed", why);
                    }
                    let itself = || reach::DRAWN.iter().any(|f| initial_fields.contains_key(f));
                    let laid = laid(*f, k, Some(*parent), &itself);
                    if let Err(why) = reach::check(*f, v, laid).and(reach::points(*f, None, v)) {
                        return refuse(here, reach::TOO_LARGE, why);
                    }
                    // #8148: the ground's palette, on the open ground alone and a palette of the list
                    if let Err(why) = crate::ground_palette::check(*f, k, v) {
                        return refuse(here, crate::ground_palette::UNKNOWN, why);
                    }
                    let outlined = || {
                        crate::arrival::is_ground(&pk)
                            && initial_fields.contains_key(&crate::arrival::OUTLINE)
                    };
                    if let Err(why) = crate::mood::check(*f, k, false, outlined, v) {
                        return refuse(here, crate::mood::MALFORMED, why);
                    }
                }
                if let Ref::Node(p) = parent {
                    parents.push((i, *p));
                }
                new.insert(
                    *name,
                    New {
                        kind: k.to_owned(),
                        parent: *parent,
                    },
                );
                if initial_fields
                    .get(&7)
                    .is_some_and(|v| crate::effects::read_id(v).is_ok())
                {
                    doorways.insert(Ref::New(*name));
                }
                fields.extend(
                    initial_fields
                        .iter()
                        .map(|(k, v)| (*k, v.clone()))
                        .map(|(k, v)| ((Ref::New(*name), k), v)),
                );
                changed.insert(Ref::New(*name));
            }
            Op::Move { node, at } => {
                let (k, parent) = named(*node)?;
                let Some(parent) = parent else {
                    return refuse(here, "edit.root", "the zone's root does not move");
                };
                let (pk, _) = named(parent)?;
                admits((&pk, parent), (&k, *node), at.slot)?;
                if let Ref::Node(id) = node {
                    reads.push((i, *id));
                }
                changed.insert(*node);
                moves.insert(*node);
            }
            Op::Set { node, field, to } => {
                if *field == openings::F_DOORWAYS && linked.contains(node) {
                    return refuse(here, openings::ROW, openings::SET_FIRST);
                }
                if *field == DOOR_GEOMETRY {
                    return refuse(
                        here,
                        "edit.doorway-geometry",
                        "owned geometry is written only by the doorway operation",
                    );
                }
                if let Some((code, words)) = crate::fields::world_only(*field) {
                    return refuse(here, code, words);
                }
                let (k, parent) = named(*node)?;
                // #8148: the ground's palette, on the open ground alone and a palette of the list
                if let Err(why) = crate::ground_palette::check(*field, &k, to) {
                    return refuse(here, crate::ground_palette::UNKNOWN, why);
                }
                let on_ground = |p: Ref| named(p).is_ok_and(|(k, _)| crate::arrival::is_ground(&k));
                let outlined = || {
                    parent.is_some_and(on_ground) && value(*node, crate::arrival::OUTLINE).is_some()
                };
                if let Err(why) = crate::mood::check(*field, &k, parent.is_none(), outlined, to) {
                    return refuse(here, crate::mood::MALFORMED, why);
                }
                if defined::is_definition(&k) {
                    return refuse(
                        here,
                        "kind.invalid",
                        "a definition never changes: define the new revision",
                    );
                }
                // #3700: an owner or access mark is checked as it is written.
                if let Err(why) = crate::who_may::check_mark(*field, to) {
                    return refuse(here, "edit.owner-malformed", why);
                }
                if let Err(why) = crate::tint::check(*field, to) {
                    return refuse(here, "edit.tint-malformed", why);
                }
                if let Err(why) = crate::weathered::check(*field, to) {
                    return refuse(here, "edit.weathered-malformed", why);
                }
                if !shows(*field, to) {
                    return refuse(here, "edit.shown-as", defined::SHOWN_AS_MEANT);
                }
                parents.extend(shown_by(*field, to).map(|id| (i, id)));
                if let Err(why) = crate::road::check(*field, to) {
                    return refuse(here, "edit.road-malformed", why);
                }
                let laid = laid(*field, &k, parent, &|| drawn(*node));
                if let Err(why) = reach::check(*field, to, laid) {
                    return refuse(here, reach::TOO_LARGE, why);
                }
                if reach::has_points(*field)
                    && let Err(why) = reach::points(*field, value(*node, *field).as_ref(), to)
                {
                    return refuse(here, reach::TOO_LARGE, why);
                }
                // #5006: where new Souls arrive, on the world's root: a place of the world, or none.
                if *field == crate::arrival::F_ARRIVAL {
                    if named(*node)?.1.is_some() {
                        return refuse(
                            here,
                            crate::arrival::UNKNOWN,
                            "the arrival is set on the world's root",
                        );
                    }
                    let place = match crate::arrival::read(to) {
                        Ok(p) => p,
                        Err(why) => return refuse(here, crate::arrival::UNKNOWN, why),
                    };
                    if let Some(place) = place {
                        let on_ground = |parent: Ref| {
                            named(parent).is_ok_and(|(k, _)| crate::arrival::is_ground(&k))
                        };
                        let is_place = matches!(named(Ref::Node(place)), Ok((_, Some(parent)))
                            if crate::arrival::is_place(&place_fields(Ref::Node(place)), on_ground(parent)));
                        if !is_place {
                            return refuse(
                                here,
                                crate::arrival::UNKNOWN,
                                format!(
                                    "{} is not a place of this world: an area or a line on the open ground",
                                    show(place)
                                ),
                            );
                        }
                    }
                }
                written = write_size(here, written, encoded_len(to))?;
                if let Ref::Node(id) = node {
                    reads.push((i, *id));
                }
                fields.insert((*node, *field), to.clone());
                changed.insert(*node);
                if let (openings::F_DOORWAYS, Ref::Node(id)) = (*field, node) {
                    opens.insert(*id, i);
                }
                if *field == 7 {
                    if crate::effects::read_id(to).is_ok() {
                        doorways.insert(*node);
                    } else {
                        doorways.remove(node);
                    }
                }
            }
            Op::Rows { node, field, rows } | Op::RowsOut { node, field, rows } => {
                let out = matches!(op, Op::RowsOut { .. });
                // #5006: the world's arrival is set whole, checked as a place; rows would skip that check.
                if *field == crate::arrival::F_ARRIVAL {
                    return refuse(
                        here,
                        crate::arrival::UNKNOWN,
                        "the arrival is set whole, a place's id or none, never in rows",
                    );
                }
                if let Some((code, words)) = crate::fields::world_only(*field) {
                    return refuse(here, code, words);
                }
                if crate::mood::whole(*field) {
                    return refuse(here, crate::mood::MALFORMED, crate::mood::SET_WHOLE);
                }
                if *field == crate::ground_palette::F_GROUND_PALETTE {
                    return refuse(
                        here,
                        crate::ground_palette::UNKNOWN,
                        "the ground's palette is set whole, never in rows",
                    );
                }
                if *field == DOOR_GEOMETRY || *field == 7 {
                    return refuse(
                        here,
                        "edit.rows",
                        "a door's link and owned geometry are not rows",
                    );
                }
                if rows.is_empty() {
                    return refuse(
                        here,
                        "edit.rows",
                        "a rows operation carries at least one row",
                    );
                }
                let (k, parent) = named(*node)?;
                let now = value(*node, *field);
                let left = match out.then(|| rows_out(now.as_ref(), rows)).transpose() {
                    Ok(left) => left,
                    Err((name, why)) => return refuse(here, name, why),
                };
                let merged = match &left {
                    Some(left) => Ok(rows_left(now.as_ref(), left)),
                    None => rows_merged(now.as_ref(), rows),
                };
                let to = match merged {
                    Ok(to) => to,
                    // #8380: a cells row made on other bytes than the field holds was planned on an older field.
                    Err(cells::BASIS) => {
                        return refuse(
                            here,
                            "edit.stale",
                            "a cells row was made on other bytes than its row holds now",
                        );
                    }
                    Err(why) => {
                        return refuse(
                            here,
                            "edit.rows",
                            format!(
                                "rows go into a field of rows, each at least two values, or a cells row \
                                 on the row it names ({why})"
                            ),
                        );
                    }
                };
                if let Err(why) = crate::tint::check(*field, &to) {
                    return refuse(here, "edit.tint-malformed", why);
                }
                if let Err(why) = crate::weathered::check(*field, &to) {
                    return refuse(here, "edit.weathered-malformed", why);
                }
                if !shows(*field, &to) {
                    return refuse(here, "edit.shown-as", defined::SHOWN_AS_MEANT);
                }
                if let Err(why) = crate::road::check(*field, &to) {
                    return refuse(here, "edit.road-malformed", why);
                }
                let laid = laid(*field, &k, parent, &|| drawn(*node));
                if !out && let Err(why) = reach::check(*field, &Value::Array(rows.clone()), laid) {
                    return refuse(here, reach::TOO_LARGE, why);
                }
                if let Err(why) = reach::points(*field, now.as_ref(), &to) {
                    return refuse(here, reach::TOO_LARGE, why);
                }
                let kept = |v: &Value| tree.keeps_in_blocks(*field, v);
                let alone = !fields.contains_key(&(*node, *field))
                    && now.as_ref().is_some_and(kept)
                    && kept(&to);
                let more = match &left {
                    Some(left) => rows_out_size(left, &to, alone),
                    None => rows_size(rows, &to, alone),
                };
                written = write_size(here, written, more)?;
                if let Ref::Node(id) = node {
                    reads.push((i, *id));
                }
                fields.insert((*node, *field), to);
                changed.insert(*node);
                if let (openings::F_DOORWAYS, Ref::Node(id)) = (*field, node) {
                    opens.insert(*id, i);
                }
            }
            Op::LinkOut { link, field } => {
                if let Some((code, words)) = crate::fields::world_only(*field) {
                    return refuse(here, code, words);
                }
                let there = tree.link(*link).filter(|_| !links_gone.contains(link));
                let there = there
                    .filter(|(_, ends, ..)| !ends.iter().any(|e| gone.contains(&Ref::Node(*e))));
                let Some((ty, ends, owner, _)) = there else {
                    return refuse(here, openings::MISSING, openings::not_here(*link));
                };
                let at = ends[usize::from(owner == End::Second)];
                let door = hanging(hung.get_or_init(|| hung_in(tree)), &fields, &gone, *link);
                let door = door.map(|d| (ref_text(d), d == Ref::Node(at)));
                let now = value(Ref::Node(at), *field);
                let to = match openings::taken_out((*link, ty.as_str()), *field, now.as_ref(), door)
                {
                    Ok(to) => to,
                    Err((name, why)) => return refuse(here, name, why),
                };
                written = write_size(here, written, encoded_len(&to))?;
                reads.extend(ends.map(|id| (i, id)));
                fields.insert((Ref::Node(at), *field), to);
                changed.insert(Ref::Node(at));
                links_gone.insert(*link);
            }
            Op::Link {
                name,
                ty,
                ends,
                owner,
                field,
                row,
                door,
                bare,
            } => {
                if new.contains_key(name) || !links.insert(*name) {
                    return refuse(here, "edit.name-twice", format!("{name} is placed twice"));
                }
                if *bare && (*field != 0 || !row.is_empty() || door.is_some()) {
                    return refuse(
                        here,
                        "edit.link",
                        "a bare link writes no field, row or door",
                    );
                }
                if ty.as_str().starts_with("souls:") {
                    return refuse(
                        here,
                        "edit.link",
                        "the engine's own links are not made by an edit",
                    );
                }
                if *field == crate::tint::F_TINT {
                    return refuse(
                        here,
                        "edit.tint-malformed",
                        "a tint's rows are [part, rgb], never a link's",
                    );
                }
                if *field == crate::weathered::F_WORN {
                    return refuse(here, "edit.weathered-malformed", crate::weathered::MEANT);
                }
                if *field == defined::F_SHOWN_AS {
                    return refuse(here, "edit.shown-as", defined::SHOWN_AS_MEANT);
                }
                if *field == crate::road::F_ROAD {
                    return refuse(
                        here,
                        "edit.road-malformed",
                        "how a road is driven is set whole, never a link's row",
                    );
                }
                if *field == crate::arrival::F_ARRIVAL {
                    return refuse(
                        here,
                        crate::arrival::UNKNOWN,
                        "the arrival is a place's id or none, never a link's row",
                    );
                }
                if crate::mood::whole(*field) {
                    return refuse(here, crate::mood::MALFORMED, crate::mood::SET_WHOLE);
                }
                if *field == crate::ground_palette::F_GROUND_PALETTE {
                    return refuse(
                        here,
                        crate::ground_palette::UNKNOWN,
                        "the ground's palette is set whole, never a link's row",
                    );
                }
                if let Some((code, words)) = crate::fields::world_only(*field) {
                    return refuse(here, code, words);
                }
                if *field == DOOR_GEOMETRY
                    || *field == 7
                    || ends[0] == ends[1]
                    || row.len() > LINK_ROW_MOST
                {
                    return refuse(
                        here,
                        "edit.link",
                        format!(
                            "two distinct ends and a row of at most {LINK_ROW_MOST} values in a field other than 7 or {DOOR_GEOMETRY}"
                        ),
                    );
                }
                for end in ends {
                    named(*end)?;
                    if let Ref::Node(id) = end {
                        reads.push((i, *id));
                    }
                }
                let at = ends[usize::from(*owner == End::Second)];
                if !*bare && !matches!(value(at, *field), None | Some(Value::Array(_))) {
                    return refuse(here, "edit.link", "the owner's field is not a list of rows");
                }
                changed.insert(at);
                linked.insert(at);
                if let Some(door) = door {
                    named(*door)?;
                    let linked = match door {
                        Ref::Node(id) => tree
                            .handle(*id)
                            .and_then(|h| tree.node(h))
                            .and_then(|n| {
                                n.fields()
                                    .get(&7)
                                    .and_then(|v| crate::effects::read_id(v).ok())
                            })
                            .is_some_and(|link| tree.link(link).is_some()),
                        Ref::New(_) => false,
                    };
                    if linked || !doorways.insert(*door) {
                        return refuse(here, "edit.doorway", "the door already has a doorway");
                    }
                    if let Ref::Node(id) = door {
                        reads.push((i, *id));
                    }
                    changed.insert(*door);
                }
            }
            Op::Doorway {
                name,
                door,
                from,
                to,
                at,
                width,
                height,
                wall,
                closed,
                open,
                ..
            } => {
                if new.contains_key(name) || !links.insert(*name) {
                    return refuse(here, "edit.name-twice", format!("{name} is placed twice"));
                }
                for rows in [closed, open] {
                    if let Err(why) = reach::check(SOLIDS, &Value::Array(rows.clone()), false) {
                        return refuse(here, reach::TOO_LARGE, why);
                    }
                }
                let (kind, parent) = named(*door)?;
                let already_linked = match door {
                    Ref::Node(id) => tree
                        .handle(*id)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| {
                            n.fields()
                                .get(&7)
                                .and_then(|v| crate::effects::read_id(v).ok())
                        })
                        .is_some_and(|link| tree.link(link).is_some()),
                    Ref::New(_) => false,
                };
                if already_linked || !doorways.insert(*door) {
                    return refuse(here, "edit.doorway", "the door already has a doorway");
                }
                if parent != Some(*from)
                    || from == to
                    || *width <= 0
                    || *height <= 0
                    || at
                        .iter()
                        .chain([width, height])
                        .any(|n| n.checked_mul(1000).is_none())
                {
                    return refuse(
                        here,
                        "edit.doorway",
                        "a door belongs to its owning end; distinct ends and positive dimensions are required",
                    );
                }
                if !copy.header().kinds.iter().any(|k| k.as_str() == kind)
                    || kinds.get(&kind).is_none_or(|k| k.owner != "thing")
                {
                    return refuse(here, "edit.kind-unknown", kind);
                }
                for end in [*from, *to] {
                    let (kind, _) = named(end)?;
                    if kinds.get(&kind).is_none_or(|k| k.owner != "place") {
                        return refuse(here, "edit.doorway", "a doorway joins places");
                    }
                }
                wall_of(*wall, [*from, *to])?;
                let solids = doorway_solids(
                    &value(*wall, SOLIDS).unwrap_or(Value::Array(Vec::new())),
                    closed,
                    open,
                )
                .map_err(|name| Refused {
                    op: here,
                    name,
                    detail: "the exact authored closed wall rows must match".into(),
                })?;
                fields.insert((*wall, SOLIDS), solids.clone());
                geometry.insert(
                    i,
                    DoorGeometry {
                        wall: *wall,
                        solids,
                    },
                );
                owned.insert(*door, (*wall, closed.clone(), open.clone(), [*from, *to]));
                changed.insert(*wall);
                for r in [*door, *from, *to, *wall] {
                    if let Ref::Node(id) = r {
                        reads.push((i, id));
                    }
                }
                changed.extend([*door, *from]);
                linked.insert(*from);
            }
            Op::Remove { node } => {
                let (rk, parent) = named(*node)?;
                if parent.is_none() {
                    return refuse(here, "edit.root", "the zone's root is not removed");
                }
                // The link a door hangs in, as the batch has left it: one it was taken out of before stays.
                let hangs = value(*node, openings::F_HANGS);
                if defined::is_definition(&rk) {
                    let full = match node {
                        Ref::Node(id) => tree
                            .handle(*id)
                            .and_then(|h| tree.node(h))
                            .and_then(|n| defined::named(n.fields()).map(str::to_owned)),
                        Ref::New(n) => made
                            .iter()
                            .find(|(j, _)| matches!(&edit.ops[**j], Op::Place { name, .. } if name == n))
                            .map(|(_, (full, _, _, _))| full.clone()),
                    };
                    definitions_gone.extend(full.map(|f| (i, f)));
                }
                let patch = if let Some(patch) = owned.get(node) {
                    Some(patch.clone())
                } else if let Some(metadata) = value(*node, DOOR_GEOMETRY) {
                    let Value::Array(row) = metadata else {
                        return refuse(here, "edit.doorway-geometry", "owned geometry is an array");
                    };
                    let [wall, Value::Array(closed), Value::Array(open)] = row.as_slice() else {
                        return refuse(
                            here,
                            "edit.doorway-geometry",
                            "owned geometry is [wall,closed,open]",
                        );
                    };
                    let wall = crate::effects::read_id(wall).map_err(|_| Refused {
                        op: here,
                        name: "edit.doorway-geometry",
                        detail: "owned geometry wall is an id".into(),
                    })?;
                    let link = value(*node, 7).and_then(|v| crate::effects::read_id(&v).ok());
                    let Some((ty, ends, owner, _)) = link.and_then(|link| tree.link(link)) else {
                        return refuse(
                            here,
                            "edit.doorway-geometry",
                            "owned geometry requires its doorway link",
                        );
                    };
                    if ty.as_str() != "eden:doorway" || owner != crate::world_model::End::First {
                        return refuse(
                            here,
                            "edit.doorway-geometry",
                            "owned geometry requires its owned doorway",
                        );
                    }
                    Some((
                        Ref::Node(wall),
                        closed.clone(),
                        open.clone(),
                        ends.map(Ref::Node),
                    ))
                } else {
                    None
                };
                if let Some((wall, closed, open, ends)) = patch {
                    wall_of(wall, ends)?;
                    // Validate both encodings even if an incompatible current wall would refuse first.
                    doorway_solids(&Value::Array(closed.clone()), &closed, &open).map_err(
                        |name| Refused {
                            op: here,
                            name,
                            detail: "invalid stored doorway geometry".into(),
                        },
                    )?;
                    let solids = doorway_solids(
                        &value(wall, SOLIDS).unwrap_or(Value::Array(Vec::new())),
                        &open,
                        &closed,
                    )
                    .map_err(|name| Refused {
                        op: here,
                        name,
                        detail: "the owned open wall rows no longer match".into(),
                    })?;
                    fields.insert((wall, SOLIDS), solids.clone());
                    geometry.insert(i, DoorGeometry { wall, solids });
                    if let Ref::Node(wall) = wall {
                        reads.push((i, wall));
                    }
                    changed.insert(wall);
                }
                // A door's removal also changes its passage's owner; concurrent edits to its rows must be stale.
                if let Some(link) = hangs.and_then(|v| crate::effects::read_id(&v).ok())
                    && let Some((ty, ends, owner, _)) = tree.link(link)
                {
                    let at = ends[usize::from(owner == crate::world_model::End::Second)];
                    reads.push((i, at));
                    // Its opening goes with it, link and row.
                    if ty.as_str() == openings::DOORWAY {
                        links_gone.insert(link);
                        let rows = (Ref::Node(at), openings::F_DOORWAYS);
                        let now = fields.get(&rows).cloned().or_else(|| {
                            let n = tree.handle(at).and_then(|h| tree.node(h))?;
                            n.fields().get(&openings::F_DOORWAYS).cloned()
                        });
                        if let Some(now) = now {
                            fields.insert(rows, openings::without(&now, link));
                        }
                    }
                }
                // The subtree on the copy (a placed node's is in the batch), each node read and changed.
                let mut stack: Vec<Ref> = vec![*node];
                while let Some(r) = stack.pop() {
                    if let Ref::Node(id) = r {
                        reads.push((i, id));
                        if let Some(cs) = tree.handle(id).and_then(|h| tree.children(h)) {
                            stack.extend(
                                cs.iter()
                                    .filter_map(|c| tree.node(*c))
                                    .map(|n| Ref::Node(n.id())),
                            );
                        }
                    }
                    stack.extend(
                        new.iter()
                            .filter(|(_, x)| x.parent == r)
                            .map(|(n, _)| Ref::New(*n)),
                    );
                    changed.insert(r);
                    gone.insert(r);
                    if changed.len() > NODES_MOST {
                        break;
                    }
                }
            }
        }
        if changed.len() > NODES_MOST {
            return refuse(
                here,
                "edit.too-many-nodes",
                format!("over {NODES_MOST} changed nodes"),
            );
        }
    }
    // #11801: the openings of a thing whose rows the batch wrote go together with their links, and their doors with them.
    for (owner, i) in &opens {
        let at = Ref::Node(*owner);
        if gone.contains(&at) {
            continue;
        }
        let h = tree.handle(*owner);
        let there = h.and_then(|h| tree.links_of(h)).unwrap_or(&[]);
        let links: Vec<Id> = there
            .iter()
            .filter(|e| !links_gone.contains(&e.link))
            .filter_map(|e| Some((e.link, tree.link(e.link)?)))
            .filter(|(_, (ty, ends, by, _))| {
                ty.as_str() == openings::DOORWAY
                    && ends[usize::from(*by == End::Second)] == *owner
                    && !ends.iter().any(|e| gone.contains(&Ref::Node(*e)))
            })
            .map(|(link, _)| link)
            .collect();
        let door = |link: Id| {
            let d = hanging(hung.get_or_init(|| hung_in(tree)), &fields, &gone, link)?;
            let held = match d {
                Ref::Node(id) => tree.handle(id).and_then(|h| tree.node(h)),
                Ref::New(_) => None,
            };
            let was = held.and_then(|n| n.fields().get(&crate::tree::F_SCALE).cloned());
            let now = fields.get(&(d, crate::tree::F_SCALE)).or(was.as_ref());
            Some(openings::Hung {
                door: ref_text(d),
                itself: d == at,
                moves: moves.contains(&d) || matches!(d, Ref::New(_)),
                sizes: [was.as_ref(), now].map(openings::size),
            })
        };
        let was = h.and_then(|h| tree.node(h));
        let was = was
            .as_ref()
            .and_then(|n| n.fields().get(&openings::F_DOORWAYS));
        let now = fields.get(&(at, openings::F_DOORWAYS));
        if let Err((name, why)) = openings::go_together(was, now, &links, &links_gone, &door) {
            return refuse(Some(*i), name, why);
        }
    }
    // `kind.in-use`: a removed definition's kind is still the kind of a thing the batch leaves (#3697).
    for (i, full) in &definitions_gone {
        let left = |r: Ref| {
            let mut at = Some(r);
            for _ in 0..crate::world_model::DEPTH_LIMIT + 1 {
                let Some(x) = at else { return true };
                if gone.contains(&x) {
                    return false;
                }
                at = match x {
                    Ref::New(n) => new.get(&n).map(|p| p.parent),
                    Ref::Node(id) => tree
                        .handle(id)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| n.parent())
                        .map(Ref::Node),
                };
            }
            true
        };
        // #11801: a thing that is only shown as it uses it too, while no other revision of that name stays.
        let left_out = |f: &String| definitions_gone.iter().any(|(_, g)| g == f);
        let last =
            !(defined_names.iter()).any(|f| f != full && plain(f) == plain(full) && !left_out(f));
        let shown = |r: Ref| {
            let held = |id| tree.handle(id).and_then(|h| tree.node(h));
            let now = match (fields.get(&(r, defined::F_SHOWN_AS)), r) {
                (Some(v), _) => Some(v.clone()),
                (None, Ref::Node(id)) => {
                    held(id).and_then(|n| n.fields().get(&defined::F_SHOWN_AS).cloned())
                }
                (None, Ref::New(_)) => None,
            };
            last && defined::shown_as(now.as_ref()) == Some(plain(full))
        };
        let placed = new
            .iter()
            .filter(|(n, x)| x.kind == *full || shown(Ref::New(**n)))
            .map(|(n, _)| Ref::New(*n));
        let mut stack = vec![tree.root()];
        let mut users = Vec::new();
        while let Some(h) = stack.pop() {
            if let Some(n) = tree.node(h)
                && (n.kind().as_str() == full || shown(Ref::Node(n.id())))
            {
                users.push(Ref::Node(n.id()));
            }
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        }
        if let Some(user) = users.into_iter().chain(placed).find(|r| left(*r)) {
            return refuse(
                Some(*i),
                "kind.in-use",
                format!(
                    "{} is still a {}; remove what uses it first",
                    ref_text(user),
                    plain(full)
                ),
            );
        }
        // A definition the batch leaves whose form still creates it.
        let gone_names: BTreeSet<&str> = definitions_gone.iter().map(|(_, f)| f.as_str()).collect();
        let kept = defined::nodes(tree)
            .into_iter()
            .filter(|(_, f, _)| !gone_names.contains(f.as_str()))
            .filter_map(|(_, f, b)| defined::stored(&f, &b))
            .map(|d| (d.full.clone(), d.entry.clone()))
            .chain(
                made.values()
                    .filter(|(f, ..)| !gone_names.contains(f.as_str()))
                    .map(|(f, _, _, e)| (f.clone(), e.clone())),
            );
        for (by, entry) in kept {
            if let Some((_, _, movement)) = (own_moves::references(&entry).into_iter())
                .find(|(_, of, _)| of == full && by != *of)
            {
                return refuse(
                    Some(*i),
                    "kind.in-use",
                    format!(
                        "{} still uses the movement {movement} of {}; remove or change it first",
                        plain(&by),
                        plain(full)
                    ),
                );
            }
            if defined::creates(&entry).contains(&full.as_str()) {
                return refuse(
                    Some(*i),
                    "kind.in-use",
                    format!(
                        "{}'s forms still create a {}; remove or change it first",
                        plain(&by),
                        plain(full)
                    ),
                );
            }
        }
    }
    claims::judge(&edit, copy)?;
    Ok(Checked {
        edit,
        reads,
        parents,
        geometry,
        stood: None,
        through: None,
        afloat: BTreeSet::new(),
    })
}

/// The definitions a batch makes (#3697), each a place of `souls:kind` at the zone's root holding its record as bytes
/// in field [`defined::ENTRY`]: checked ([`defined::read`]), and its fields made the canonical record and the full name
/// it defines, which every replica reads. By the operation that makes each: the full name and its rules.
/// By the operation that makes each definition: its full name, its rules and the solids a thing of it stands as.
type Made = BTreeMap<usize, (String, Kind, Option<Value>, crate::rules::json::Value)>;

/// A kind of things that the `world` has rules of and neither pins nor defines is defined by its pin alone
/// ([`asked`]), with an empty record, as a release defines a kind it adds. Only the world's own creator asks so: a
/// helper under a claim and an operator of the site are refused by name.
fn define(edit: &mut Edit, copy: &Replica, world: &World) -> Result<Made, Refused> {
    let tree = copy.tree();
    let own = edit.actor == Actor::Creator(world.creator)
        && edit.claim.is_none()
        && !crate::operator::acts(edit.actor);
    let root = tree.node(tree.root()).map(|n| n.id());
    let boot = defined::namespaces(copy.header().kinds.iter().map(Name::as_str));
    let mut there: BTreeMap<String, Vec<u8>> = defined::nodes(tree)
        .into_iter()
        .map(|(_, full, bytes)| (full, bytes))
        .collect();
    let mut made = BTreeMap::new();
    for (i, op) in edit.ops.iter_mut().enumerate() {
        let Op::Place {
            kind,
            parent,
            fields,
            audience,
            ..
        } = op
        else {
            continue;
        };
        if !defined::is_definition(kind.as_str()) {
            continue;
        }
        let no = |name, detail: String| Refused {
            op: Some(i),
            name,
            detail,
        };
        if root.is_none_or(|r| *parent != Ref::Node(r)) {
            return Err(no(
                "kind.invalid",
                "a kind is defined at the world's root".into(),
            ));
        }
        // Every copy (the public stream's among them) must hold a kind to apply a thing of it.
        if *audience != Audience::Everyone {
            return Err(no(
                "kind.audience",
                "a kind is defined for everyone: every copy applies things of it".into(),
            ));
        }
        if let Some(full) = asked(fields).map(str::to_owned) {
            if !own {
                return Err(no(
                    "kind.not-the-creators",
                    "only the world's own creator has it define a kind by its name, and not under a claim"
                        .into(),
                ));
            }
            let pins = copy.header().kinds.iter().map(Name::as_str);
            let has = pins.chain(there.keys().map(String::as_str));
            let (kind, name) = known_new(&full, &world.kinds, has).map_err(|(n, d)| no(n, d))?;
            *fields = BTreeMap::from([
                (defined::NAME, Value::Text(name)),
                (defined::ENTRY, Value::Bytes(Vec::new())),
            ]);
            let nothing = crate::rules::json::Value::Obj(Vec::new());
            made.insert(i, (full.clone(), kind.clone(), None, nothing));
            there.insert(full, Vec::new());
            continue;
        }
        let Some(Value::Bytes(sent)) = fields.get(&defined::ENTRY) else {
            return Err(no(
                "kind.invalid",
                "the definition is its souls-entry/1 record, as bytes".into(),
            ));
        };
        let d = defined::read_new(sent, &|ns| boot.contains(ns)).map_err(|(n, d)| no(n, d))?;
        if fields
            .keys()
            .any(|k| ![defined::NAME, defined::ENTRY].contains(k))
            || fields
                .get(&defined::NAME)
                .is_some_and(|n| *n != Value::Text(Name::new(&d.full).expect("a full name")))
        {
            return Err(no(
                "kind.invalid",
                format!("a definition holds its record and its full name {}", d.full),
            ));
        }
        if let Some(bytes) = there.get(&d.full) {
            let why = if *bytes == d.bytes {
                "is defined already: place it by that name"
            } else {
                "names other bytes here"
            };
            return Err(no("kind.collision", format!("{} {why}", d.full)));
        }
        there.insert(d.full.clone(), d.bytes.clone());
        *fields = BTreeMap::from([
            (
                defined::NAME,
                Value::Text(Name::new(&d.full).expect("a full name")),
            ),
            (defined::ENTRY, Value::Bytes(d.bytes)),
        ]);
        let solids = defined::solids_of(&d.entry);
        made.insert(i, (d.full, d.kind, solids, d.entry));
    }
    if made.is_empty() {
        return Ok(made);
    }
    // #10933: a movement of another kind that a new record names is there, and the world's movements are not too many.
    let before = defined::nodes(tree).into_iter().map(|(_, full, _)| full);
    let all: Vec<_> = (before.chain(made.values().map(|(full, ..)| full.clone())))
        .filter_map(|full| defined::stored(&full, there.get(&full)?))
        .collect();
    for (i, (_, _, _, entry)) in &made {
        own_moves::fits(entry, &all).map_err(|(name, detail)| Refused {
            op: Some(*i),
            name,
            detail,
        })?;
    }
    Ok(made)
}

/// The longest full pin a kind is asked for by, bytes: a longer one is none, so no refusal repeats it.
const PIN_MOST: usize = 256;

/// The full pin a `souls:kind` node's `fields` ask for a kind by, when they hold no record: that pin's bytes in the
/// record's place, as a creator sends it, or an empty record beside the name, as the world keeps it.
pub(crate) fn asked(fields: &BTreeMap<u64, Value>) -> Option<&str> {
    let pin = match fields.get(&defined::ENTRY) {
        Some(Value::Bytes(b)) if b.is_empty() => defined::named(fields)?,
        Some(Value::Bytes(b)) => std::str::from_utf8(b).ok()?,
        _ => return None,
    };
    (pin.len() <= PIN_MOST && crate::world_model::full_pin(pin).is_some()).then_some(pin)
}

/// The kind `full` that a world may define by its pin alone: one of things among `known`, where the world `has` none of
/// that plain name.
pub(crate) fn known_new<'k, 'a>(
    full: &str,
    known: &'k BTreeMap<String, Kind>,
    mut has: impl Iterator<Item = &'a str>,
) -> Result<(&'k Kind, Name), (&'static str, String)> {
    if let Some(there) = has.find(|k| plain(k) == plain(full)) {
        let why = format!("{there} is a kind of this world: place it by that name");
        return Err(("kind.collision", why));
    }
    match (
        known.get(full).filter(|k| k.owner == "thing"),
        Name::new(full),
    ) {
        (Some(kind), Some(name)) => Ok((kind, name)),
        _ => Err((
            "edit.kind-unknown",
            format!("{full} is no kind this world's release knows"),
        )),
    }
}

/// Whether the nodes a checked edit read are unchanged since it was planned, on `live`: the first that is not, as the
/// refusal. Each place's parent must still be there, and the definition of each kind a thing is shown as.
pub fn confirm(live: &Replica, c: &Checked) -> Result<(), Refused> {
    for (i, id) in &c.reads {
        if live.stamp(*id) > c.edit.planned {
            return refuse(
                Some(*i),
                "edit.stale",
                format!("{} changed after version {}", show(*id), c.edit.planned),
            );
        }
    }
    for (i, id) in &c.parents {
        if live.tree().handle(*id).is_none() {
            return refuse(Some(*i), "edit.stale", format!("{} is gone", show(*id)));
        }
    }
    in_use_live(live, c)?;
    // The claim check reads the root's claims and every ancestor's pose, which the read set does not hold: run it
    // again on the live copy, so a claim committed since the check still binds (#3879 review). Cheap and deterministic.
    claims::judge(&c.edit, live)
}

/// `kind.in-use` again on the live copy (#3697 review): a thing a Soul's form made of a definition's kind after the
/// check, which the read set cannot hold, still refuses that definition's removal. Only a batch that removes a
/// definition pays for the walk.
fn in_use_live(live: &Replica, c: &Checked) -> Result<(), Refused> {
    let removed: Vec<(Option<usize>, Id)> = c
        .edit
        .ops
        .iter()
        .enumerate()
        .filter_map(|(i, op)| match op {
            Op::Remove {
                node: Ref::Node(id),
            } => Some((Some(i), *id)),
            _ => None,
        })
        .collect();
    let shown = (c.edit.ops.iter())
        .filter_map(|op| match op {
            Op::Set {
                node: Ref::Node(id),
                field: defined::F_SHOWN_AS,
                to,
            } => Some((*id, to.clone())),
            _ => None,
        })
        .collect();
    in_use_on(live.tree(), &removed, &shown)
}

/// `kind.in-use` for removing `removed` (each with the operation that removes it, if any) from `tree`: a removed
/// definition whose kind is still the kind of a thing left. An edit's commit and an undo or redo (`sim::edit::undo`,
/// on the checker's copy and at the tick) both ask it, so no reversal removes a kind a thing still has (#3697
/// re-review). `shown`: what the same edit leaves things shown as ([`defined::F_SHOWN_AS`], #11801), where it writes
/// that; a definition that a thing left is only shown as is in use too, while no other revision of its name stays. Only
/// removing a definition pays for the walk.
pub fn in_use_on(
    tree: &crate::tree::Tree,
    removed: &[(Option<usize>, Id)],
    shown: &BTreeMap<Id, Value>,
) -> Result<(), Refused> {
    let gone: Vec<(Option<usize>, String)> = removed
        .iter()
        .filter_map(|(i, id)| {
            let n = tree.node(tree.handle(*id)?)?;
            if !defined::is_definition(n.kind().as_str()) {
                return None;
            }
            defined::named(n.fields()).map(|f| (*i, f.to_owned()))
        })
        .collect();
    if gone.is_empty() {
        return Ok(());
    }
    let removed: BTreeSet<Id> = removed.iter().map(|(_, id)| *id).collect();
    let stays: BTreeSet<String> = (defined::nodes(tree).into_iter())
        .filter(|(id, _, _)| !removed.contains(id))
        .map(|(_, full, _)| plain(&full).to_owned())
        .collect();
    let mut stack = vec![tree.root()];
    while let Some(h) = stack.pop() {
        let Some(n) = tree.node(h) else { continue };
        if removed.contains(&n.id()) {
            continue;
        }
        let shown = (shown.get(&n.id())).or_else(|| n.fields().get(&defined::F_SHOWN_AS));
        let shown = defined::shown_as(shown).filter(|name| !stays.contains(*name));
        let of = |f: &String| f == n.kind().as_str() || shown == Some(plain(f));
        if let Some((i, full)) = gone.iter().find(|(_, f)| of(f)) {
            return refuse(
                *i,
                "kind.in-use",
                format!(
                    "{} is still a {}; remove what uses it first",
                    show(n.id()),
                    plain(full)
                ),
            );
        }
        stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
    }
    Ok(())
}

/// The batch an undo or redo reverses, by the sequence of its first effect: a creator's effect caused by an earlier
/// effect. None for any other effect.
pub fn reverses(e: &Effect) -> Option<u64> {
    match (e.envelope.actor, e.envelope.cause) {
        (Actor::Creator(_), Cause::Effect(first)) => Some(first),
        _ => None,
    }
}

/// The safety rule's failures (G2, #2761): an edit, a thing set down, a lock or an undo that would bury a Soul's body,
/// change what it is using, or leave it no way out is refused before it commits, by one of these names.
pub const BURIES: &str = "edit.would-bury";
pub const IN_USE: &str = "edit.in-use";
pub const CUTS_OFF: &str = "edit.would-cut-off";

/// How a body uses a thing an edit touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Its pose is in one of the thing's slots (what it sits or lies in).
    In,
    /// Its support is the thing's surface (a counter, a table, a stair: a perch).
    On,
    /// The thing is a child of one of its body's slots (in its hand).
    Holds,
}

/// One body the safety rule finds unsafe: which failure, the Soul, where its body is (the node its pose is in, and the
/// point there, µm), and the thing it uses with how, when that is what the edit touches, or the thing whose place it
/// is held in, when that place loses its way out (#8000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsafe {
    pub name: &'static str,
    pub soul: Id,
    pub node: Id,
    pub at: Vec3,
    pub thing: Option<(Id, Use)>,
    /// The slot of `thing` the body is held in, when the refusal is about that place's way out (#8000), or about what
    /// fills that place (#8844: `node` and `at` are then where the place is, on its floor).
    pub slot: Option<u64>,
    /// #8844: where the body sits in `thing` is not known (its slot has no point anywhere): the refusal says so, and
    /// `node` and `at` are only its pose.
    pub place_unknown: bool,
}

/// Micrometres as metres to the centimetre.
fn metres(v: i64) -> String {
    let sign = if v < 0 { "-" } else { "" };
    let a = v.unsigned_abs();
    format!("{sign}{}.{:02}", a / 1_000_000, a % 1_000_000 / 10_000)
}

impl Unsafe {
    /// The refusal's text: the Soul, the place and a fix.
    pub fn text(&self) -> String {
        let soul = show(self.soul);
        let place = format!(
            "node {} at ({}, {}) m",
            show(self.node),
            metres(self.at.x),
            metres(self.at.z)
        );
        match (self.name, self.thing) {
            (IN_USE, Some((t, how))) => {
                let t = show(t);
                let (how, place) = match (how, self.slot) {
                    // #8844: where it sits, and in which place, or that where it sits is not known.
                    (Use::In, Some(n)) if self.place_unknown => {
                        ("is in", format!(", place {n}, where it sits not known"))
                    }
                    (Use::In, Some(n)) => ("is in", format!(", place {n}, at {place}")),
                    // Its pose is in the thing's frame: the thing is the place.
                    (Use::In, None) => ("is in", String::new()),
                    (Use::On, _) => ("rests on", format!(", on {place}")),
                    (Use::Holds, _) => ("holds", format!(", on {place}")),
                };
                format!(
                    "Soul {soul} {how} {t}{place}; fix: leave {t} as it is until the Soul is done with it, or edit \
                     something else"
                )
            }
            (BURIES, _) => format!(
                "would bury Soul {soul} where it stands, on {place}; fix: keep what the edit places or moves clear \
                 of that spot by the body's radius, or make the edit once the Soul has moved"
            ),
            // A body held in a place whose rise loses every exit (#8000): the place's thing is named.
            (CUTS_OFF, Some((t, _))) => format!(
                "would leave Soul {soul} no way out of its place in {}{}, at {place}; fix: keep the ground round \
                 that place's stand point clear, and the step to it, or make the edit once the Soul has left",
                show(t),
                self.slot.map(|n| format!(", slot {n}")).unwrap_or_default()
            ),
            _ => format!(
                "would leave Soul {soul} no way out, on {place}; fix: keep a way from there to the open ground \
                 passable (a doorway, stair or gap a body can pass), or make the edit once the Soul has left"
            ),
        }
    }

    /// As a refusal of the whole batch.
    pub fn refused(&self) -> Refused {
        Refused {
            op: None,
            name: self.name,
            detail: self.text(),
        }
    }
}

/// A node an edit names, in a refusal: its id, or the name the edit places it by.
fn ref_text(r: Ref) -> String {
    match r {
        Ref::Node(id) => crate::world_model::show(id),
        Ref::New(n) => format!("name {n}"),
    }
}

#[cfg(test)]
mod doorway_geometry_tests {
    use super::*;
    fn row(x: u64) -> Value {
        Value::Array(vec![Value::Uint(x); 9])
    }
    #[test]
    fn doorway_solids_preserve_unrelated_rows_and_refuse_ambiguous_or_incompatible_patches() {
        let (closed, a, b, unrelated) = (row(1), row(2), row(3), row(4));
        let original = Value::Array(vec![unrelated.clone(), closed.clone()]);
        let open = doorway_solids(
            &original,
            std::slice::from_ref(&closed),
            &[a.clone(), b.clone()],
        )
        .unwrap();
        assert_eq!(
            open,
            Value::Array(vec![unrelated.clone(), a.clone(), b.clone()])
        );
        assert_eq!(
            doorway_solids(
                &open,
                &[a.clone(), b.clone()],
                std::slice::from_ref(&closed)
            )
            .unwrap(),
            original
        );
        assert_eq!(
            doorway_solids(
                &original,
                std::slice::from_ref(&a),
                std::slice::from_ref(&b)
            ),
            Err("edit.doorway-wall-changed")
        );
        assert_eq!(
            doorway_solids(
                &Value::Array(vec![closed.clone(), closed.clone()]),
                std::slice::from_ref(&closed),
                std::slice::from_ref(&a)
            ),
            Err("edit.doorway-wall-changed")
        );
        assert_eq!(
            doorway_solids(
                &original,
                &[closed.clone(), closed.clone()],
                std::slice::from_ref(&a)
            ),
            Err("edit.doorway-wall-changed")
        );
        assert_eq!(
            doorway_solids(&original, std::slice::from_ref(&closed), &[a.clone(), a]),
            Err("edit.doorway-wall-changed")
        );
        assert_eq!(
            doorway_solids(&original, &[closed], &[Value::Array(vec![])]),
            Err("edit.doorway-geometry")
        );
    }
    /// #10541: rows go out of a field each by the hash of the whole row, those that stay keep their order, and one that is
    /// another by now, or gone, or named twice or by no hash, lets none go.
    #[test]
    fn rows_go_out_by_their_hash_or_not_at_all() {
        let list = |v: Vec<Value>| Value::Array(v);
        let named =
            |x: u64, b: u8| list(vec![Value::Uint(x), Value::Nint(0), Value::Bytes(vec![b])]);
        let all = list((0..5).map(|x| named(x, 1)).collect());
        let out = |r: &Value| {
            let Value::Array(v) = r else { panic!("a row") };
            let hash = Value::Bytes(row_hash(r).expect("a row").to_vec());
            list(vec![v[0].clone(), v[1].clone(), hash])
        };
        let of = |xs: &[u64]| xs.iter().map(|x| out(&named(*x, 1))).collect::<Vec<_>>();
        for (gone, first, stay) in [
            (vec![4, 3], 3, vec![]),
            (vec![1, 3], 1, vec![2, 4]),
            (vec![0], 0, vec![1, 2, 3, 4]),
            (vec![0, 1, 2, 3, 4], 0, vec![]),
        ] {
            let left = rows_out(Some(&all), &of(&gone)).expect("they are there");
            let rest: Vec<Value> = stay.iter().map(|x| named(*x, 1)).collect();
            assert_eq!(left, (first, rest));
            let kept = (0..5).filter(|x| !gone.contains(x)).map(|x| named(x, 1));
            assert_eq!(rows_left(Some(&all), &left), list(kept.collect()));
        }
        // The hash of one row, as a creator's own tools work it out: SHA-256 of 84 29 19012c 44 00010000 41 04.
        let row = list(vec![
            Value::Nint(9),
            Value::Uint(300),
            Value::Bytes(vec![0, 1, 0, 0]),
            Value::Bytes(vec![4]),
        ]);
        let hex: String = row_hash(&row)
            .expect("a row")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "3d241dd36871d4e5bc0aa9d8835f748255e707f04a3880a06b47820ba84a6138"
        );
        let why = |out: &[Value]| rows_out(Some(&all), out).expect_err("refused");
        let (name, words) = why(&[out(&named(1, 1)), out(&named(2, 9))]);
        assert_eq!(name, ROWS_CHANGED);
        assert!(words.contains("(2, -1)"), "{words}");
        let (name, words) = why(&[out(&named(7, 1))]);
        assert_eq!(name, ROWS_CHANGED);
        assert!(words.contains("(7, -1)"), "{words}");
        assert_eq!(rows_out(None, &of(&[1])).unwrap_err().0, ROWS_CHANGED);
        let short = list(vec![
            Value::Uint(1),
            Value::Nint(0),
            Value::Bytes(vec![1; 31]),
        ]);
        for bad in [
            vec![out(&named(1, 1)), out(&named(1, 1))],
            vec![short],
            vec![named(1, 1)],
        ] {
            assert_eq!(why(&bad).0, "edit.rows");
        }
    }
}
