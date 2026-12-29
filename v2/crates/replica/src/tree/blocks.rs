//! A field of tiles as blocks (large worlds): the open ground's terrain is one field of the ground's node, 21 KB a
//! tile, so 86 MB on a square of 4 km. Held as one record it passed the log's, the gateway's and the stream's limits,
//! and one edited tile sent it whole again. A field such as that is cut into records of a bounded size.
//!
//! - **Which fields** ([`squares`]): read from the value alone, never from its number or its node. Rows of whole
//!   numbers and byte strings, the first two of each its place on a grid, no place twice, [`super::BIG_FIELD`] bytes or
//!   more and [`ROW_LEAST`] a row or more. So the same value has the same records, whatever it was before. Such a
//!   field can name no node: an id is a list, and no row holds one.
//! - **A block** holds the rows of [`SIDE`] by [`SIDE`] places, on squares counted from place 0:
//!   `{1: id, 5: audience, 12: field, 14: [where each row stands in the field, ...], 15: [row packed, ...]}`. A row is
//!   packed alone ([`packed`]): squares of 32-bit numbers (heights) as differences first, then `stream::lz`.
//! - **An index** names them, at most [`INDEX_MOST`]: `{1: id, 5: audience, 10: [hash, ...],
//!   11: [[x, z, bytes, bytes whole], ...], 12: field, 13: level}`. 11 says which square each named record holds, its
//!   size, so a reader can ask for the near ones first and never for more at once than a frame holds, and the size of
//!   its rows as the field holds them, so a reader knows what the field is whole before it opens it. At level 0 it
//!   names blocks; past [`INDEX_MOST`] of them, squares of [`UP`] by [`UP`] get an index each, and an index a level up
//!   names those.
//! - **The field's record** (the node's key 0 names it, as every big field's) is the top index.
//! - Every record has its node's audience and is hashed with its label, as the field's one record was.
//!
//! An edit changes the blocks of its tiles and the indexes over them. The tree keeps the rest ([`Kept`]), so each
//! block is packed and hashed once a change.

use super::seal::{bytes_of, purpose, read_audience};
use super::{BIG_FIELD, R, refuse};
use crate::encode::{Value, decode, encoded_len};
use crate::ids::{Hash, Id};
use crate::stream::lz;
use crate::world_model::Audience;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// Places along a block's side: a block of terrain is 4 by 4 tiles, 256 m, the square the page draws at once.
pub const SIDE: i64 = 4;
/// Squares along the side of the square one level up: [`INDEX_MOST`] of them.
pub const UP: i64 = 8;
/// The most records an index names.
pub const INDEX_MOST: usize = 64;
/// No index is of a level above this: six steps up, all the blocks there is room for ([`PLACES`]) lie in 16 squares.
const LEVEL_MOST: u64 = 6;
/// A field is cut only when its rows take this many bytes each or more, over the whole field: small rows would make
/// more records than they save bytes.
pub const ROW_LEAST: usize = 1024;

/// Fields below this number and places nearer than this to 0 are cut: what [`key`] has room for.
const FIELDS: u64 = 1 << 16;
const PLACES: i64 = 1 << 21;

/// The world's root's field that says its fields of tiles are cut into blocks, in a world whose header doesn't: one made
/// before there were any, turned since ([`mark`]). The world alone writes it, as an entry of its log, so every copy of it
/// turns at that entry ([`super::Tree::tiles_in_blocks`]) and its header, which its whole log names, stays as it is.
/// [`unmark`] turns it back, for a build that reads no blocks. An edit that names it is refused [`IN_BLOCKS_REFUSED`].
pub const F_IN_BLOCKS: u64 = 168;
/// The refusal of an edit that writes [`F_IN_BLOCKS`].
pub const IN_BLOCKS_REFUSED: &str = "edit.tiles-in-blocks";

/// What [`F_IN_BLOCKS`] holds in a world that was turned.
pub fn mark() -> Value {
    Value::Uint(1)
}

/// What it holds in a world that was turned back: its tiles are in one piece, as when it was made.
pub fn unmark() -> Value {
    Value::Uint(0)
}

/// Whether the fields of a world's root say that it was turned, and not back since.
pub fn marked(root: &BTreeMap<u64, Value>) -> bool {
    matches!(root.get(&F_IN_BLOCKS), Some(Value::Uint(1)))
}

/// The key a block's or an index's record is kept under beside its node's (`super::Sealed`'s `ids`): above every
/// field number and below [`super::CHUNK_KEY`].
pub const BLOCK_KEY: u64 = 1 << 62;

const LIST: u64 = 10;
const NAMED: u64 = 11;
const FIELD: u64 = 12;
const LEVEL: u64 = 13;
const PLACE: u64 = 14;
const ROWS: u64 = 15;

/// A square's place: on the grid of blocks at level 0, of [`UP`] by [`UP`] of the level below at each one above.
pub type At = (i64, i64);

fn bad<T>(what: &str) -> R<T> {
    refuse("checkpoint-record", what)
}

/// Whose records they are: the node, its audience, the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Of {
    pub id: Id,
    pub audience: Audience,
    pub field: u64,
}

/// A whole number as it is encoded, either sign; none for any other value.
pub(crate) fn number(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

/// The square of the row whose first two values are `x` and `z`.
fn square(x: &Value, z: &Value) -> Option<At> {
    let one = |v| number(v).filter(|n| (-PLACES..PLACES).contains(n));
    Some((one(x)?.div_euclid(SIDE), one(z)?.div_euclid(SIDE)))
}

/// The square each row of the field `n` lies in, when the field is cut into blocks (the module's first rule); none
/// when it is not, and is one record.
pub fn squares(n: u64, v: &Value) -> Option<Vec<At>> {
    let Value::Array(rows) = v else { return None };
    // Most big fields are told apart by their first row, before their size is counted.
    let Some(Value::Array(first)) = rows.first() else {
        return None;
    };
    square(first.first()?, first.get(1)?)?;
    if n >= FIELDS || encoded_len(v) < BIG_FIELD.max(rows.len().saturating_mul(ROW_LEAST)) {
        return None;
    }
    let mut places = BTreeSet::new();
    rows.iter()
        .map(|row| {
            let Value::Array(row) = row else { return None };
            let plain = |v: &Value| matches!(v, Value::Uint(_) | Value::Nint(_) | Value::Bytes(_));
            let [x, z, ..] = row.as_slice() else {
                return None;
            };
            let at = square(x, z)?;
            (row.iter().all(plain) && places.insert((number(x)?, number(z)?))).then_some(at)
        })
        .collect()
}

/// Whether the field `n`, being `v`, is cut into blocks.
pub fn in_blocks(n: u64, v: &Value) -> bool {
    squares(n, v).is_some()
}

/// The squares a rows change touches ([`crate::effects::Change::Rows`]), its cells rows' too; none when a row's place
/// is not read, and then nothing kept of the field stands.
pub fn touched(rows: &[Value]) -> Option<BTreeSet<At>> {
    rows.iter()
        .map(|r| match r {
            Value::Array(r) => square(r.first()?, r.get(1)?),
            r => {
                let [x, z] = crate::edit::cells::key(r).ok()?;
                square(x, z)
            }
        })
        .collect()
}

/// The key a record is kept under: which field's, its level (0 a block, an index one above what it names) and its
/// square. [`squares`] and [`FIELDS`] bound each part.
fn key(field: u64, level: u64, at: At) -> u64 {
    const HALF: i64 = PLACES / SIDE;
    let part = |v: i64| (v + HALF) as u64;
    BLOCK_KEY | field << 44 | level << 40 | part(at.0) << 20 | part(at.1)
}

// --- Packing a row -----------------------------------------------------------------------------------------------------

/// The side of the square grid of 32-bit numbers `len` bytes make, when they make one.
fn side(len: usize) -> Option<usize> {
    let n = len / 4;
    let w = n.isqrt();
    (len.is_multiple_of(4) && w >= 2 && w * w == n).then_some(w)
}

/// What a height is foretold from: its neighbours one back, one row up and across, 0 at the corner. Exact on a slope.
fn foretold(grid: &[i32], w: usize, i: usize) -> i32 {
    match (i % w, i / w) {
        (0, 0) => 0,
        (_, 0) => grid[i - 1],
        (0, _) => grid[i - w],
        _ => grid[i - 1]
            .wrapping_add(grid[i - w])
            .wrapping_sub(grid[i - w - 1]),
    }
}

/// Bytes that are a square grid of 32-bit little-endian numbers as `[side, differences]`, each from what its
/// neighbours foretell, zigzag, as a varint; as they are when that does not halve them.
pub(crate) fn folded(v: &Value) -> Value {
    let Value::Bytes(b) = v else { return v.clone() };
    let Some(w) = side(b.len()) else {
        return v.clone();
    };
    let grid: Vec<i32> = b
        .chunks_exact(4)
        .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let mut out = Vec::with_capacity(grid.len());
    for (i, h) in grid.iter().enumerate() {
        let d = h.wrapping_sub(foretold(&grid, w, i));
        let mut z = ((d << 1) ^ (d >> 31)) as u32;
        while z >= 0x80 {
            out.push(z as u8 | 0x80);
            z >>= 7;
        }
        out.push(z as u8);
        if out.len() * 2 >= b.len() {
            return v.clone();
        }
    }
    Value::Array(vec![Value::Uint(w as u64), Value::Bytes(out)])
}

pub(crate) fn unfolded(v: Value) -> R<Value> {
    let Value::Array(pair) = v else { return Ok(v) };
    let [Value::Uint(w), Value::Bytes(b)] = pair.as_slice() else {
        return bad("a packed grid is [side, differences]");
    };
    // Each number takes a byte or more, so the bytes there are bound the grid before anything is reserved.
    let w = usize::try_from(*w).unwrap_or(usize::MAX);
    let Some(n) = w.checked_mul(w).filter(|n| w >= 2 && *n <= b.len()) else {
        return bad("a packed grid's side is not its numbers'");
    };
    let mut grid: Vec<i32> = Vec::with_capacity(n);
    let mut at = 0;
    for i in 0..n {
        let mut z: u32 = 0;
        for shift in (0..35).step_by(7) {
            let Some(&byte) = b.get(at) else {
                return bad("a packed grid ends early");
            };
            at += 1;
            z |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                break;
            }
            if shift == 28 {
                return bad("a packed grid's number is too long");
            }
        }
        let d = (z >> 1) as i32 ^ -((z & 1) as i32);
        grid.push(foretold(&grid, w, i).wrapping_add(d));
    }
    if at != b.len() {
        return bad("a packed grid holds more than its numbers");
    }
    Ok(Value::Bytes(
        grid.iter().flat_map(|n| n.to_le_bytes()).collect(),
    ))
}

/// A row as a block holds it: its grids [`folded`], encoded, packed.
fn packed(row: &Value) -> R<Vec<u8>> {
    let Value::Array(row) = row else {
        return bad("a row is not a list");
    };
    bytes_of(&Value::Array(row.iter().map(folded).collect())).map(|b| lz::pack(&b))
}

fn unpacked(bytes: &[u8]) -> R<Value> {
    match decode(&lz::unpack(bytes)?) {
        Ok(d) => match d.value {
            Value::Array(row) => Ok(Value::Array(
                row.into_iter().map(unfolded).collect::<R<_>>()?,
            )),
            _ => bad("a packed row is not a list"),
        },
        Err(e) => refuse("checkpoint-record", e.to_string()),
    }
}

// --- The records -------------------------------------------------------------------------------------------------------

fn int(n: i64) -> Value {
    crate::hash::int(n)
}

/// A record as kept: its hash, its size, that of the rows under it as the field holds them, and its bytes until a seal
/// has given them.
#[derive(Clone, Debug)]
struct Record {
    hash: Hash,
    size: u64,
    whole: u64,
    bytes: Option<Vec<u8>>,
}

/// A record as an index names it: its square, its hash, its size and that of the rows under it.
#[derive(Clone, Copy)]
struct Named {
    at: At,
    hash: Hash,
    size: u64,
    whole: u64,
}

impl Record {
    fn of(of: &Of, whole: u64, own: impl IntoIterator<Item = (u64, Value)>) -> R<Record> {
        let mut m = BTreeMap::from([
            (1, of.id.to_value()),
            (5, crate::hash::audience(of.audience)),
            (FIELD, Value::Uint(of.field)),
        ]);
        m.extend(own);
        let bytes = bytes_of(&Value::Map(m))?;
        Ok(Record {
            hash: Hash::of(purpose(of.audience), &bytes),
            size: bytes.len() as u64,
            whole,
            bytes: Some(bytes),
        })
    }

    fn named(&self, at: At) -> Named {
        Named {
            at,
            hash: self.hash,
            size: self.size,
            whole: self.whole,
        }
    }

    fn block(of: &Of, rows: &[Value], places: &[u64]) -> R<Record> {
        let mut whole = 0;
        let mut packs = Vec::with_capacity(places.len());
        for p in places {
            let row = &rows[*p as usize];
            whole += encoded_len(row) as u64;
            packs.push(Value::Bytes(packed(row)?));
        }
        let places = places.iter().map(|p| Value::Uint(*p)).collect();
        Record::of(
            of,
            whole,
            [(PLACE, Value::Array(places)), (ROWS, Value::Array(packs))],
        )
    }

    fn index(of: &Of, level: u64, named: &[Named]) -> R<Record> {
        let list = named.iter().map(|n| n.hash.to_value()).collect();
        let squares = named
            .iter()
            .map(|n| {
                Value::Array(vec![
                    int(n.at.0),
                    int(n.at.1),
                    Value::Uint(n.size),
                    Value::Uint(n.whole),
                ])
            })
            .collect();
        Record::of(
            of,
            named.iter().map(|n| n.whole).sum(),
            [
                (LIST, Value::Array(list)),
                (NAMED, Value::Array(squares)),
                (LEVEL, Value::Uint(level)),
            ],
        )
    }
}

/// A field's records as the tree keeps them between changes: a block whose rows did not change is not packed or
/// hashed again, and a record is given to one seal.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    /// Whose they are, once cut.
    of: Option<Of>,
    /// Each block, and where its rows stand in the field.
    blocks: BTreeMap<At, (Vec<u64>, Record)>,
    /// The indexes under the top one, by level and square.
    indexes: BTreeMap<(u64, At), Record>,
    top: Option<Record>,
    /// Whether the records are the field's as it is now: a change lets go of the blocks it touches and clears this.
    whole: bool,
    /// Whether a seal has something to take: records not given yet, or places given before that hold none now.
    due: bool,
    /// The places seals were given records for.
    given: BTreeSet<u64>,
}

/// The blocks of the squares a change touched, cut once for every copy of a tree that makes the change
/// ([`super::rowed`]).
pub struct Cut {
    of: Of,
    blocks: BTreeMap<At, (Vec<u64>, Record)>,
}

impl Cut {
    /// Those of the field `to` that `rows` made of `now`: where the rows it names lie, and those past its new length,
    /// which are gone. None when the field is not cut into blocks.
    pub fn new(of: Of, now: &Value, to: &Value, rows: &[Value]) -> Option<Cut> {
        let (Value::Array(was), Value::Array(is)) = (now, to) else {
            return None;
        };
        let mut touched = self::touched(rows)?;
        touched.extend(self::touched(was.get(is.len()..).unwrap_or_default())?);
        let mut places: BTreeMap<At, Vec<u64>> = BTreeMap::new();
        for (i, at) in squares(of.field, to)?.into_iter().enumerate() {
            if touched.contains(&at) {
                places.entry(at).or_default().push(i as u64);
            }
        }
        let block = |(at, places): (At, Vec<u64>)| {
            let record = Record::block(&of, is, &places).ok()?;
            Some((at, (places, record)))
        };
        let blocks = places.into_iter().map(block).collect::<Option<_>>()?;
        Some(Cut { of, blocks })
    }
}

/// Where a seal puts what it gives: the records, whose each is, and the places that hold none any more.
pub struct Giving<'a> {
    pub nodes: &'a mut Vec<(Hash, Vec<u8>)>,
    pub ids: &'a mut Vec<(Id, u64)>,
    pub gone: &'a mut Vec<(Id, u64)>,
}

impl Kept {
    /// The field's record's hash, when nothing changed since it was cut.
    pub fn hash(&self) -> Option<Hash> {
        self.top.as_ref().filter(|_| self.whole).map(|t| t.hash)
    }

    /// These with no record's bytes: all that naming the field again needs ([`Kept::cut`]).
    pub fn names(&self) -> Kept {
        let name = |r: &Record| Record { bytes: None, ..*r };
        let blocks = self.blocks.iter();
        Kept {
            of: self.of,
            blocks: blocks
                .map(|(at, (places, r))| (*at, (places.clone(), name(r))))
                .collect(),
            ..Kept::default()
        }
    }

    /// The field changed: in the rows of these squares alone, or anywhere.
    pub fn changed(&mut self, squares: Option<&BTreeSet<At>>) {
        self.whole = false;
        match squares {
            Some(s) => self.blocks.retain(|at, _| !s.contains(at)),
            None => self.blocks.clear(),
        }
    }

    /// Takes the blocks that were `cut` of the field as it now is, where these are of the same one: [`Kept::cut`] packs them
    /// no more.
    pub fn take(&mut self, cut: &Cut) {
        if self.of == Some(cut.of) {
            let blocks = cut.blocks.iter();
            self.blocks.extend(blocks.map(|(at, b)| (*at, b.clone())));
        }
    }

    /// Cuts the field `v`, whose rows lie in `squares` ([`squares`]): packs the blocks not kept, names them, and gives
    /// the field's record's hash.
    pub fn cut(&mut self, of: Of, v: &Value, squares: &[At]) -> R<Hash> {
        let Value::Array(rows) = v else {
            return bad("a field in blocks is not a list");
        };
        if self.of != Some(of) {
            self.blocks.clear();
            self.of = Some(of);
        }
        let mut places: BTreeMap<At, Vec<u64>> = BTreeMap::new();
        for (i, at) in squares.iter().enumerate() {
            places.entry(*at).or_default().push(i as u64);
        }
        self.blocks
            .retain(|at, (stood, _)| places.get(at) == Some(stood));
        for (at, places) in places {
            if let Entry::Vacant(e) = self.blocks.entry(at) {
                let record = Record::block(&of, rows, &places)?;
                e.insert((places, record));
            }
        }
        let mut old = std::mem::take(&mut self.indexes);
        // An index named as before is the one kept, so a seal that has its bytes is not given them again.
        let mut same = |level: u64, at: At, new: Record| match old.remove(&(level, at)) {
            Some(r) if r.hash == new.hash => r,
            _ => new,
        };
        let mut named: Vec<Named> = self
            .blocks
            .iter()
            .map(|(at, (_, r))| r.named(*at))
            .collect();
        let mut level = 0;
        while named.len() > INDEX_MOST {
            let mut up: BTreeMap<At, Vec<Named>> = BTreeMap::new();
            for n in named {
                let (x, z) = n.at;
                up.entry((x.div_euclid(UP), z.div_euclid(UP)))
                    .or_default()
                    .push(n);
            }
            named = Vec::with_capacity(up.len());
            for (at, list) in up {
                let r = same(level + 1, at, Record::index(&of, level, &list)?);
                named.push(r.named(at));
                self.indexes.insert((level + 1, at), r);
            }
            level += 1;
        }
        let top = Record::index(&of, level, &named)?;
        let hash = top.hash;
        if self.top.as_ref().is_none_or(|t| t.hash != hash) {
            self.top = Some(top);
        }
        (self.whole, self.due) = (true, true);
        Ok(hash)
    }

    /// Gives a seal every record not given yet, and the places given before that hold none now.
    pub fn give(&mut self, to: &mut Giving<'_>) {
        let Some(of) = self.of.filter(|_| self.due) else {
            return;
        };
        self.due = false;
        let blocks = self
            .blocks
            .iter_mut()
            .map(|(at, (_, r))| (key(of.field, 0, *at), r));
        let indexes = self
            .indexes
            .iter_mut()
            .map(|((level, at), r)| (key(of.field, *level, *at), r));
        let mut now = BTreeSet::new();
        for (k, r) in blocks.chain(indexes) {
            now.insert(k);
            if let Some(bytes) = r.bytes.take() {
                to.nodes.push((r.hash, bytes));
                to.ids.push((of.id, k));
            }
        }
        if let Some(top) = &mut self.top
            && let Some(bytes) = top.bytes.take()
        {
            to.nodes.push((top.hash, bytes));
            to.ids.push((of.id, of.field));
        }
        to.gone
            .extend(self.given.difference(&now).map(|k| (of.id, *k)));
        self.given = now;
    }

    /// The field is no longer cut, or no longer there: the places seals were given records for hold none.
    pub fn end(self, to: &mut Giving<'_>) {
        if let Some(of) = self.of {
            to.gone.extend(self.given.iter().map(|k| (of.id, *k)));
        }
    }
}

// --- Reading back ------------------------------------------------------------------------------------------------------

/// Gives the record a hash names: its value and its bytes.
pub type Fetch<'a> = dyn FnMut(&[u8]) -> R<(Value, Vec<u8>)> + 'a;

/// Whether a big field's record is a top index: it has no fields of its own (key 6), and names its field.
pub fn is_index(record: &BTreeMap<u64, Value>) -> bool {
    record.contains_key(&FIELD) && record.contains_key(&LIST) && !record.contains_key(&6)
}

/// The field that `record`, a block or an index, holds rows of or names them for; none for any other record.
pub fn field_of(record: &BTreeMap<u64, Value>) -> Option<u64> {
    match record.get(&FIELD) {
        Some(Value::Uint(n)) => Some(*n),
        _ => None,
    }
}

/// The bytes of the rows in an index's own blocks as the field holds them: over a field's indexes, what the field is
/// whole. 0 for an index of indexes, and for any other record.
pub fn whole(record: &BTreeMap<u64, Value>) -> u64 {
    let (true, Some(Value::Uint(0)), Some(Value::Array(named))) =
        (is_index(record), record.get(&LEVEL), record.get(&NAMED))
    else {
        return 0;
    };
    let one = |n: &Value| match n {
        Value::Array(n) => match n.as_slice() {
            [_, _, _, Value::Uint(whole)] => *whole,
            _ => 0,
        },
        _ => 0,
    };
    named.iter().map(one).fold(0, u64::saturating_add)
}

/// Each record an index names, with its size.
pub fn sizes(record: &BTreeMap<u64, Value>) -> Vec<(Vec<u8>, u64)> {
    let (Some(Value::Array(list)), Some(Value::Array(named))) =
        (record.get(&LIST), record.get(&NAMED))
    else {
        return Vec::new();
    };
    list.iter()
        .zip(named)
        .filter_map(|(h, n)| match (h, n) {
            (Value::Bytes(h), Value::Array(n)) => match n.as_slice() {
                [_, _, Value::Uint(size), _] => Some((h.clone(), *size)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

struct Reading {
    of: Of,
    rows: BTreeMap<u64, Value>,
    kept: Kept,
}

fn list(m: &mut BTreeMap<u64, Value>, k: u64) -> R<Vec<Value>> {
    match m.remove(&k) {
        Some(Value::Array(a)) => Ok(a),
        _ => refuse(
            "checkpoint-record",
            format!("a field's block or index: {k}"),
        ),
    }
}

impl Reading {
    /// A record's own keys, its node's, its audience and its field checked and taken out.
    fn own(&self, v: Value) -> R<BTreeMap<u64, Value>> {
        let Value::Map(mut m) = v else {
            return bad("not a map");
        };
        let of = [
            (1, self.of.id.to_value()),
            (5, crate::hash::audience(self.of.audience)),
            (FIELD, Value::Uint(self.of.field)),
        ];
        for (k, want) in of {
            if m.remove(&k) != Some(want) {
                return bad("a field's block or index is another's");
            }
        }
        Ok(m)
    }

    fn end(m: &BTreeMap<u64, Value>) -> R<()> {
        match m.keys().next() {
            None => Ok(()),
            Some(k) => refuse(
                "checkpoint-record",
                format!("a field's block or index holds key {k}, which this build does not read"),
            ),
        }
    }

    /// The index `m` and everything under it, which must be of level `want` (the top's: any there is), asked before
    /// anything under it is read; gives the bytes of the rows under it.
    fn index(
        &mut self,
        mut m: BTreeMap<u64, Value>,
        want: Option<u64>,
        fetch: &mut Fetch<'_>,
    ) -> R<u64> {
        let Some(Value::Uint(level)) = m.remove(&LEVEL) else {
            return bad("an index without its level");
        };
        if level > LEVEL_MOST || want.is_some_and(|w| w != level) {
            return bad("an index of another level");
        }
        let (hashes, named) = (list(&mut m, LIST)?, list(&mut m, NAMED)?);
        Self::end(&m)?;
        if hashes.len() != named.len() || hashes.is_empty() {
            return bad("an index names records and squares of another number");
        }
        let mut all: u64 = 0;
        for (h, n) in hashes.into_iter().zip(named) {
            let (Value::Bytes(h), Value::Array(n)) = (h, n) else {
                return bad("an index's row is [x, z, bytes, bytes whole]");
            };
            let [x, z, Value::Uint(size), Value::Uint(whole)] = n.as_slice() else {
                return bad("an index's row is [x, z, bytes, bytes whole]");
            };
            all = all.saturating_add(*whole);
            let (Some(x), Some(z)) = (number(x), number(z)) else {
                return bad("an index's square");
            };
            let (v, bytes) = fetch(&h)?;
            let Some(hash) = Hash::from_bytes(&h).filter(|_| bytes.len() as u64 == *size) else {
                return bad("an index's record has another size");
            };
            let record = Record {
                hash,
                size: *size,
                whole: *whole,
                bytes: Some(bytes),
            };
            let m = self.own(v)?;
            let under = if level == 0 {
                let (places, under) = self.block(m, (x, z))?;
                self.kept.blocks.insert((x, z), (places, record));
                under
            } else {
                let under = self.index(m, Some(level - 1), fetch)?;
                self.kept.indexes.insert((level, (x, z)), record);
                under
            };
            if under != *whole {
                return bad("an index's rows have another size");
            }
        }
        Ok(all)
    }

    /// Takes a block's rows; gives where they stand, and their bytes as the field holds them.
    fn block(&mut self, mut m: BTreeMap<u64, Value>, at: At) -> R<(Vec<u64>, u64)> {
        let (places, rows) = (list(&mut m, PLACE)?, list(&mut m, ROWS)?);
        Self::end(&m)?;
        if places.len() != rows.len() {
            return bad("a block holds rows and places of another number");
        }
        let (mut stood, mut whole) = (Vec::with_capacity(places.len()), 0);
        for (p, r) in places.into_iter().zip(rows) {
            let (Value::Uint(p), Value::Bytes(r)) = (p, r) else {
                return bad("a block's row");
            };
            let row = unpacked(&r)?;
            whole += encoded_len(&row) as u64;
            let in_square =
                matches!(&row, Value::Array(r) if r.len() >= 2 && square(&r[0], &r[1]) == Some(at));
            if !in_square || self.rows.insert(p, row).is_some() {
                return bad("a block's row is not in its square, or stands where another does");
            }
            stood.push(p);
        }
        Ok((stood, whole))
    }
}

/// The field `of` whole, read back from its top index `top` (its value and its bytes, named by `hash`) with everything
/// under it, and its records as a tree keeps them, none given yet: a tree read back from a checkpoint packs nothing
/// again. A record that is not whole, or not this field's, is refused (`checkpoint-record`).
pub fn read(of: Of, top: (Value, Vec<u8>), hash: &[u8], fetch: &mut Fetch<'_>) -> R<(Value, Kept)> {
    let mut r = Reading {
        of,
        rows: BTreeMap::new(),
        kept: Kept::default(),
    };
    let m = r.own(top.0)?;
    let whole = r.index(m, None, fetch)?;
    // In order of place: the last is the number of rows less one only when none is missing.
    if r.rows.last_key_value().map(|(p, _)| *p + 1) != Some(r.rows.len() as u64) {
        return bad("a field's blocks leave out a row");
    }
    let Some(hash) = Hash::from_bytes(hash) else {
        return bad("a field's record's hash");
    };
    let mut kept = r.kept;
    (kept.of, kept.whole, kept.due) = (Some(of), true, true);
    kept.top = Some(Record {
        hash,
        size: top.1.len() as u64,
        whole,
        bytes: Some(top.1),
    });
    Ok((Value::Array(r.rows.into_values().collect()), kept))
}

/// The one record a big field was before it was cut, `{1: id, 5: audience, 6: {field: value}}`: what a client's own
/// code reads, and what an older copy kept.
pub fn as_one(of: &Of, v: Value) -> Value {
    Value::Map(BTreeMap::from([
        (1, of.id.to_value()),
        (5, crate::hash::audience(of.audience)),
        (6, Value::Map(BTreeMap::from([(of.field, v)]))),
    ]))
}

/// The block of one square of the field `of`, whose rows are those at `places` in it, in order.
pub(crate) fn block(of: Of, rows: &[Value], places: &[u64]) -> R<(Hash, Vec<u8>)> {
    let r = Record::block(&of, rows, places)?;
    Ok((r.hash, r.bytes.unwrap_or_default()))
}

/// The rows of a block's record `v`, in the field's order; refused when it is not the block at `at` of the field `of`.
pub(crate) fn rows_of(of: Of, at: At, v: Value) -> R<Vec<Value>> {
    let mut r = Reading {
        of,
        rows: BTreeMap::new(),
        kept: Kept::default(),
    };
    let m = r.own(v)?;
    r.block(m, at)?;
    Ok(r.rows.into_values().collect())
}

/// Whose field a top index holds.
pub fn of(record: &BTreeMap<u64, Value>) -> Option<Of> {
    let (Some(id), Some(a), Some(Value::Uint(field))) =
        (record.get(&1), record.get(&5), record.get(&FIELD))
    else {
        return None;
    };
    Some(Of {
        id: crate::effects::read_id(id).ok()?,
        audience: read_audience(a).ok()?,
        field: *field,
    })
}

/// The records a field written as one ([`as_one`]) is cut into, the top index last, when it is a field that is cut.
pub fn cut_again(one: &BTreeMap<u64, Value>) -> Option<Vec<(Hash, Vec<u8>)>> {
    let (Some(id), Some(a), Some(Value::Map(fields)), 3) =
        (one.get(&1), one.get(&5), one.get(&6), one.len())
    else {
        return None;
    };
    let (Some((field, v)), 1) = (fields.first_key_value(), fields.len()) else {
        return None;
    };
    let of = Of {
        id: crate::effects::read_id(id).ok()?,
        audience: read_audience(a).ok()?,
        field: *field,
    };
    records(of, v)
        .ok()?
        .map(|r| r.into_iter().map(|(_, h, b)| (h, b)).collect())
}

/// A record with the key it is kept under and its hash.
type Keyed = (u64, Hash, Vec<u8>);

/// Every record of the field `of`, worked out whole and nothing kept, each with the key it is kept under, the top
/// index last; none when the field is not cut.
pub fn records(of: Of, v: &Value) -> R<Option<Vec<Keyed>>> {
    let Some(at) = squares(of.field, v) else {
        return Ok(None);
    };
    let mut kept = Kept::default();
    kept.cut(of, v, &at)?;
    let (mut nodes, mut ids, mut gone) = (Vec::new(), Vec::new(), Vec::new());
    kept.give(&mut Giving {
        nodes: &mut nodes,
        ids: &mut ids,
        gone: &mut gone,
    });
    Ok(Some(
        ids.into_iter()
            .zip(nodes)
            .map(|((_, k), (h, b))| (k, h, b))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Scope;

    /// An index that names one of its own level, or is of a level no field reaches, is refused before what that one
    /// names is read, however deep it would lead.
    #[test]
    fn an_index_of_another_level_is_refused_before_what_it_names() {
        let of = Of {
            id: Id::new(Scope([1; 16]), 1).unwrap(),
            audience: Audience::Everyone,
            field: 25,
        };
        // 40 by 40 places are 100 blocks: an index over indexes.
        let rows = (0..40 * 40).map(|k| {
            let bytes = Value::Bytes(vec![1; 1100]);
            Value::Array(vec![int(k % 40), int(k / 40), bytes])
        });
        let v = Value::Array(rows.collect());
        let records = records(of, &v).unwrap().unwrap();
        let (_, top, _) = records.iter().find(|(k, ..)| *k == 25).unwrap();
        let top = top.to_bytes();
        let all: BTreeMap<Vec<u8>, Vec<u8>> = records
            .into_iter()
            .map(|(_, h, b)| (h.to_bytes(), b))
            .collect();
        let value = |b: &[u8]| decode(b).unwrap().value;
        let read_as = |level: Option<u64>| {
            let Value::Map(mut m) = value(&all[&top]) else {
                panic!("a record is a map")
            };
            assert_eq!(m[&LEVEL], Value::Uint(1));
            if let Some(level) = level {
                m.insert(LEVEL, Value::Uint(level));
            }
            let mut records = 0;
            let r = read(of, (Value::Map(m), all[&top].clone()), &top, &mut |h| {
                records += 1;
                Ok((value(&all[h]), all[h].clone()))
            });
            (r.map(|(v, _)| v).map_err(|e| e.name), records)
        };
        assert_eq!(read_as(None), (Ok(v), 104), "4 indexes and 100 blocks");
        for (level, most) in [(0, 1), (2, 1), (LEVEL_MOST + 1, 0), (u64::MAX, 0)] {
            let (r, records) = read_as(Some(level));
            assert_eq!(r, Err("checkpoint-record"), "level {level}");
            assert!(records <= most, "level {level}: {records} records read");
        }
    }
}
