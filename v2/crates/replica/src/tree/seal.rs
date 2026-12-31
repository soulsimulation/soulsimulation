//! The tree's half of a checkpoint (Engine v2 K5, #2669; contracts T3 and T11): each node's hash, the records a
//! checkpoint writes, and a tree read back from them. The files, the trigger and the restart are `sim::checkpoint`.
//!
//! - **A node's record** is `{1: id, 2: kind, 3: parent, 4: slot, 5: audience, 6: fields, 7: pose, 8: hand-off,
//!   9: links, 10: children}`: 3 and 4 when it has them, 7 while still and 8 while moving (none for the zone's root),
//!   9 the links it owns that share its audience, `[[id, link], ...]` in id order, and 10 the hashes of its children
//!   that share its audience, in id order. Its hash is T3's: `souls/state-public/1` for a public node,
//!   `souls/state-private/1` for a private one, over the record's bytes, so it covers its children's hashes.
//! - **A long child list is chunked** (#6675, while [`CHUNKED`] or [`Tree::chunk_children`] says so): past [`CHUNK`] children, field 10 lists the hashes of chunk records
//!   `{5: audience, 10: [hash, ...]}`, each the next run of children's hashes in id order (and chunks of chunks past
//!   [`CHUNK`] chunks), hashed with the node's audience's label. A chunk has no id (key 1): a reader that walks field
//!   10 reads its hashes as the node's children. A child that moves changes its chunk's record and its parent's short
//!   list, not a record of every sibling's hash. Where a run ends is chosen by the children's ids, not their places
//!   (#6689, [`cuts`]): a child that joins or leaves mid-list changes its own chunk, not every chunk after it.
//! - **A big field is a record of its own** (#4713): a field whose value takes [`BIG_FIELD`] bytes or more (the open
//!   ground's terrain tiles, megabytes) is left out of field 6, and the record's key 0 names it, `[[field, hash],
//!   ...]` in field order. Its record is `{1: id, 5: audience, 6: {field: value}}`, hashed with the node's audience's
//!   label. A child that moves changes its parent's record (field 10), and with it every ancestor's, but no big
//!   field's record: a sync after a Soul walks on the ground fetches the ground's small record, not its terrain. The
//!   tree keeps each big field's hash while the node itself is unchanged, so a seal hashes the terrain once, and gives
//!   its bytes once. A flight carries its nodes' fields whole.
//! - **A node's larger fields are records of their own** (#6687, while [`FIELDS_APART`] or
//!   [`Tree::hold_fields_apart`] says so): a field of [`FIELD_APART`] bytes or more is held apart as a big field is,
//!   in the same shape (key 0). A change anywhere below a node re-sends its record; this keeps its larger fields out
//!   of that record. The zone's root (the calendar's offsets, about 5 KB on Eden) is the one every follow re-sent.
//!   The rule reads the field alone, never the node's children: whether a field is apart never tells a reader of
//!   one audience, or one outside a closed container, that a child it may not see is there.
//! - **A field of tiles is cut into blocks** (`blocks`), in a world that says so ([`Tree::tiles_in_blocks`]): the open
//!   ground's terrain, a big field, is many records of a bounded size under an index, which key 0 names in the place of
//!   the one record. An edited tile changes its block and the indexes over it.
//! - **Public and private are hashed apart** (T3 rule 11): no hash covers a node, a link or a timer of another
//!   audience. A node whose parent has another audience (and the zone's root) is a **top**, listed by its audience.
//! - **An audience's record** is `{1: audience, 2: [top hash, ...], 3: links, 4: timers, 5: flights}`, the tops in
//!   id order, 3 the links its audience holds that their owner's record does not (an owner of another audience), 4
//!   the timers of its nodes and 5 the subtrees in flight whose root is its; the public one adds `{6: next,
//!   7: arrived, 8: time}`. Its hash, with its audience's label, is that audience's **state hash**. The root record
//!   (`sim::checkpoint`) names each.
//! - **Sealing hashes only what changed:** a change marks its node and the node's ancestors (`touch` in the tree), and
//!   a seal walks down from the tops into marked nodes only. The tops, loose links, timers and flights are listed
//!   again at each seal: a scan without hashing, small beside hashing every node.
//! - **Timers are the smallest seam** while K9 builds the due list: written whole, per audience, at each seal.
//! - **A record is read whole or refused** ([`Tree::unseal`], `checkpoint-record`; #5211): a node's, an audience's,
//!   a link's, a timer's, a flight's or a big field's record that holds a key this build does not read is never read
//!   in part. A build that left the key out would run the world without what it held and write the next checkpoint
//!   without it (Eden's terrain, 25 Nov). So a new key in any of these records is a change of format: a build from
//!   before it refuses the checkpoint by name and uses an older one, or does not start. A node's fields (field 6)
//!   are data, carried whole whatever their numbers. A newer build reads every older record: 3, 4, 7, 8 and 0 may
//!   be absent.
//! - **The state hash each tick** (K20, #3395; [`Tree::state_hashes`]) is the same audiences' hashes, worked out the
//!   same way under a mark of its own: a change clears both marks, the state hash sets only its own and keeps no
//!   record, so it never takes a record from the next checkpoint; a seal sets both. A tree no part has touched since
//!   the last gives the same hashes without a scan. [`Tree::state_hashes_whole`] hashes every node, for checks.
//! - **A large node keeps its head** (#1960): a record's children (field 10) come last, so its bytes are a head (the
//!   rest) and then its children's hashes. The state hash keeps SHA-256 past the head of a node whose head is
//!   [`HEAD_KEPT`] bytes or more, and while only nodes below it change takes just its children's hashes again: with
//!   Souls walking on Eden's ground (megabytes of fields), a tick no longer hashes the ground's fields. A change to
//!   the node itself lets its head go; attaching or taking out a child keeps it.

use super::blocks::{self, BLOCK_KEY, Kept, Of};
use super::{Away, Big, Life, LinkRec, Moved, NONE, NodeRec, Place, R, Tree, Where, refuse, show};
use crate::effects::{Header, TimerState, read_id};
use crate::encode::{Name, Value, decode, encode, encoded_len, to_hex};
use crate::ids::{Hash, Id, Purpose, Scope, Sha256};
use crate::pose::{Frame, HandOff, Pose};
use crate::time::TimeEffect;
use crate::world_model::{Audience, End};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// A node's head (its record up to its children) of this many bytes or more is kept between state hashes
/// ([`Tree::head`]): below it, encoding the record again costs less than keeping a SHA-256 state per node.
const HEAD_KEPT: usize = 4096;

/// A node's field whose value takes this many bytes or more is a record of its own (#4713), named by its hash from
/// the node's record (key 0): the size of a big record, which `sync::Records` keeps longer (`sync::BIG_RECORD`).
pub const BIG_FIELD: usize = 64 * 1024;

/// Each of a node's big fields' record hashes, by field ([`BIG_FIELD`]).
type Bigs = BTreeMap<u64, Hash>;

/// A node lists at most this many child hashes (field 10) (#6675): a node with more lists the hashes of chunk
/// records instead, each `{5: audience, 10: [hash, ...]}` holding the next run of about this many ([`cuts`]), in id
/// order, and chunks of chunks past this many chunks. One child that moves changes its chunk's record, not a list of
/// every sibling: a step on Eden's open ground (2,226 children) re-sends a chunk of about 2.5 KB (at most 9 KB), not
/// 80 KB.
pub const CHUNK: usize = 64;

/// Whether a new tree chunks its child lists ([`CHUNK`]). On since #7165: every client a world accepts (the pin's
/// `minVersion`) reads chunk records. [`Tree::chunk_children`] sets it for one tree (tests, measurements).
pub const CHUNKED: bool = true;

/// A field whose value takes this many bytes or more is a record of its own (#6687), as a big field is
/// ([`BIG_FIELD`]): a change below the node re-sends the node's record, never this field's.
pub const FIELD_APART: usize = 1024;

/// Whether a new tree holds a node's larger fields apart ([`FIELD_APART`]); a checkpoint written with them apart
/// is read back so ([`Tree::unseal`]). On since #7165: every client a world accepts (the pin's `minVersion`) reads a
/// node's fields through key 0. [`Tree::hold_fields_apart`] sets it for one tree (tests, measurements).
pub const FIELDS_APART: bool = true;

/// The key a chunk record is kept under beside its node's (`(id, CHUNK_KEY + level << 32 + index)`, [`Sealed`]'s
/// `ids`): above every field number.
pub const CHUNK_KEY: u64 = 1 << 63;

/// A chunk record of hashes ([`CHUNK`]) and its hash, with its node's audience's label.
fn chunk_record(a: Audience, hashes: &[Hash]) -> R<(Hash, Vec<u8>)> {
    let bytes = bytes_of(&Value::Map(BTreeMap::from([
        (5, audience_value(a)),
        (
            10,
            Value::Array(hashes.iter().map(|h| h.to_value()).collect()),
        ),
    ])))?;
    Ok((Hash::of(purpose(a), &bytes), bytes))
}

/// A chunk holds at least this many hashes, but the last of its list ([`cuts`]).
const CHUNK_LEAST: usize = 8;

/// A chunk holds at most this many hashes ([`cuts`]): a run with no cut by id is cut by count here.
const CHUNK_MOST: usize = 4 * CHUNK;

/// A child's id as a number spread over all 64 bits, a different one at each `level` of chunks: SplitMix64's
/// finisher over the id's scope and counter. A fixed function of the id: no clock, no draw.
fn spread(id: Id, level: u64) -> u64 {
    let s = u128::from_be_bytes(id.scope().0);
    let mut x = (s as u64)
        ^ ((s >> 64) as u64).rotate_left(29)
        ^ id.counter()
        ^ level.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Where a list of `ids` (in id order: children's, or at a level above each chunk's last child's) is cut into chunks
/// (#6689): the end of each chunk, exclusive. A chunk ends after a child whose [`spread`] id is a multiple of
/// [`CHUNK`] (one child in 64) and none of the [`CHUNK_LEAST`] − 1 before it is, so a cut depends on that child and
/// its few neighbours, never on its place in the list: a child that joins or leaves mid-list moves only the cuts
/// beside it, and every other chunk keeps its record. A chunk is also never under [`CHUNK_LEAST`] (but the last) nor
/// over [`CHUNK_MOST`]: a long run with no such child is cut by count, the one place a place in the list counts. A
/// child's id, not its hash, chooses: a body's step changes its hash, never its id, so a step never moves a cut.
fn cuts(ids: &[Id], level: u64) -> Vec<usize> {
    let mut ends = Vec::with_capacity(ids.len() / CHUNK + 1);
    let (mut start, mut last_hit) = (0usize, None::<usize>);
    for (i, id) in ids.iter().enumerate() {
        let hit = spread(*id, level).is_multiple_of(CHUNK as u64);
        let alone = last_hit.is_none_or(|j| i - j >= CHUNK_LEAST);
        if hit {
            last_hit = Some(i);
        }
        let len = i + 1 - start;
        if (hit && alone && len >= CHUNK_LEAST) || len == CHUNK_MOST {
            ends.push(i + 1);
            start = i + 1;
        }
    }
    if start < ids.len() {
        ends.push(ids.len());
    }
    ends
}

/// What a node of `id` and audience `a` lists in its field 10 for its children's `hashes` ([`CHUNK`]): the hashes
/// themselves when they are at most [`CHUNK`], else its chunks' (and their chunks'), each chunk's record given to `out`.
/// `ids` gives the children's ids, in the same order, when they are more than [`CHUNK`] and chunks are on: where
/// each chunk ends is chosen by them ([`cuts`]).
fn chunked(
    on: bool,
    id: Id,
    a: Audience,
    mut hashes: Vec<Hash>,
    ids: impl FnOnce() -> Vec<Id>,
    mut out: Option<Giving<'_>>,
) -> R<Vec<Hash>> {
    if !on || hashes.len() <= CHUNK {
        return Ok(hashes);
    }
    let mut keys = ids();
    debug_assert_eq!(keys.len(), hashes.len());
    let mut level = 0u64;
    while hashes.len() > CHUNK {
        let ends = cuts(&keys, level);
        let mut up = Vec::with_capacity(ends.len());
        let mut up_keys = Vec::with_capacity(ends.len());
        let mut from = 0;
        for (k, to) in ends.into_iter().enumerate() {
            let (h, bytes) = chunk_record(a, &hashes[from..to])?;
            if let Some((o, ids)) = out.as_mut() {
                o.push((h, bytes));
                ids.push((id, CHUNK_KEY + (level << 32) + k as u64));
            }
            up.push(h);
            // A chunk is known one level up by its last child's id: where its own run ends is chosen by those.
            up_keys.push(keys[to - 1]);
            from = to;
        }
        (hashes, keys) = (up, up_keys);
        level += 1;
    }
    Ok(hashes)
}

/// Where a seal puts the records it gives, and whose each is ([`Sealed`]'s `nodes` and `ids`).
type Giving<'a> = (&'a mut Vec<(Hash, Vec<u8>)>, &'a mut Vec<(Id, u64)>);

/// A node's big field `n` as a record of its own: `{1: id, 5: audience, 6: {n: value}}`, and its hash.
fn field_record(rec: &NodeRec, n: u64, v: &Value) -> R<(Hash, Vec<u8>)> {
    let bytes = bytes_of(&Value::Map(BTreeMap::from([
        (1, rec.id.to_value()),
        (5, audience_value(rec.audience)),
        (6, Value::Map(BTreeMap::from([(n, v.clone())]))),
    ])))?;
    Ok((Hash::of(purpose(rec.audience), &bytes), bytes))
}

/// Whose blocks a field's are (`blocks`).
pub(super) fn of(rec: &NodeRec, field: u64) -> Of {
    Of {
        id: rec.id,
        audience: rec.audience,
        field,
    }
}

/// The fields of a node held in records of their own: the big ones ([`BIG_FIELD`]), and, with `apart` on, those of
/// [`FIELD_APART`] bytes or more.
fn big_fields(rec: &NodeRec, apart: bool) -> impl Iterator<Item = (u64, &Value)> {
    let most = if apart { FIELD_APART } else { BIG_FIELD };
    rec.fields
        .iter()
        .filter(move |(_, v)| encoded_len(v) >= most)
        .map(|(n, v)| (*n, v))
}

/// What a seal gives: the records of nodes hashed again, and each audience's record, with their hashes.
pub struct Sealed {
    /// `(hash, record)` of each node whose hash was worked out again, new or not, and of each big field's record
    /// worked out again ([`BIG_FIELD`]).
    pub nodes: Vec<(Hash, Vec<u8>)>,
    /// Whose each of `nodes` is, in the same order: the node's id, and 0 for its own record or the field's number for a
    /// big field's. What lets a keeper of records let a node's old record go once a seal gives it a new one
    /// (`sync::Records`).
    pub ids: Vec<(Id, u64)>,
    /// Those a seal gave records for before that hold none now: the blocks of a field cut into fewer, or no longer cut
    /// (`blocks`).
    pub gone: Vec<(Id, u64)>,
    /// `(audience, state hash, record)`, the public audience first.
    pub audiences: Vec<(Audience, Hash, Vec<u8>)>,
}

impl Sealed {
    /// Each audience's state hash.
    pub fn hashes(&self) -> BTreeMap<Audience, Hash> {
        self.audiences.iter().map(|(a, h, _)| (*a, *h)).collect()
    }
}

/// A scan of the tree without hashing ([`Tree::scan`]): every audience, each one's tops by slot in id order, and its
/// loose links, timers and flights.
struct Scan {
    all: BTreeSet<Audience>,
    tops: BTreeMap<Audience, Vec<u32>>,
    loose: BTreeMap<Audience, BTreeMap<Id, Value>>,
    timers: BTreeMap<Audience, Vec<Value>>,
    flights: BTreeMap<Audience, Vec<Value>>,
}

pub(super) fn purpose(a: Audience) -> Purpose {
    match a {
        Audience::Everyone => Purpose::StatePublic,
        Audience::Of(_) => Purpose::StatePrivate,
    }
}

pub(super) fn bytes_of(v: &Value) -> R<Vec<u8>> {
    encode(v).or_else(|e| refuse("encoding", e.to_string()))
}

fn audience_value(a: Audience) -> Value {
    match a {
        Audience::Everyone => Value::Map(BTreeMap::from([(1, Value::Uint(1))])),
        Audience::Of(id) => Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id.to_value())])),
    }
}

fn link_value(names: &[Name], l: &LinkRec) -> Value {
    Value::Map(BTreeMap::from([
        (1, Value::Text(names[l.ty as usize].clone())),
        (
            2,
            Value::Array(vec![l.ends[0].to_value(), l.ends[1].to_value()]),
        ),
        (3, Value::Uint(u64::from(l.owner == End::Second))),
        (4, audience_value(l.audience)),
    ]))
}

fn pair(id: Id, v: Value) -> Value {
    Value::Array(vec![id.to_value(), v])
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

impl Tree {
    /// A node's record without its children (field 10), its parent given (a flight's root names the node it left),
    /// its big fields `bigs` named by key 0 and left out of field 6 (none for a flight's, which carries them whole).
    /// Field 10 must stay the record's last key (every key here below 10): [`Tree::head`] takes the record's bytes
    /// before the children as a head that ends where field 10's array begins, and checks that only in debug builds.
    fn record(&self, rec: &NodeRec, parent: Option<Id>, bigs: &Bigs) -> Value {
        let fields = if bigs.is_empty() {
            (*rec.fields).clone()
        } else {
            rec.fields
                .iter()
                .filter(|(n, _)| !bigs.contains_key(n))
                .map(|(n, v)| (*n, v.clone()))
                .collect()
        };
        let mut m = BTreeMap::from([
            (1, rec.id.to_value()),
            (2, Value::Text(self.names[rec.kind as usize].clone())),
            (5, audience_value(rec.audience)),
            (6, Value::Map(fields)),
        ]);
        if !bigs.is_empty() {
            m.insert(
                0,
                Value::Array(
                    bigs.iter()
                        .map(|(n, h)| Value::Array(vec![Value::Uint(*n), h.to_value()]))
                        .collect(),
                ),
            );
        }
        m.extend(parent.map(|p| (3, p.to_value())));
        m.extend(rec.slot.map(|s| (4, Value::Uint(s))));
        let frame = |node| Frame {
            node,
            slot: rec.slot,
        };
        match (rec.at, parent) {
            (Where::Still(p), Some(parent)) => {
                m.insert(7, p.pose(frame(parent)).to_value());
            }
            (Where::Moving(ix), Some(parent)) => {
                if let Some(mv) = self.moving[ix as usize] {
                    let h = HandOff {
                        node: rec.id,
                        at: mv.moved.at,
                        from: mv.moved.owner,
                        to: mv.moved.owner,
                        pose: mv.place.pose(frame(parent)),
                        linear: mv.moved.linear,
                        angular: mv.moved.angular,
                    };
                    m.insert(8, h.to_value());
                }
            }
            _ => {}
        }
        let owned: Vec<Value> = rec
            .links
            .iter()
            .filter_map(|e| {
                let l = self.links.get(&e.link)?;
                (l.owning() == rec.id && l.audience == rec.audience)
                    .then(|| pair(e.link, link_value(&self.names, l)))
            })
            .collect();
        m.insert(9, Value::Array(owned));
        Value::Map(m)
    }

    fn parent_id(&self, rec: &NodeRec) -> Option<Id> {
        (rec.parent != NONE).then(|| self.nodes[rec.parent as usize].id)
    }

    /// A node's record and its hash, given its children's hashes (those that share its audience, in id order) and
    /// its big fields' record hashes. Past [`CHUNK`] children it lists its chunks, whose records go to `out`.
    fn node_record(
        &self,
        slot: u32,
        children: Vec<Hash>,
        bigs: &Bigs,
        out: Option<Giving<'_>>,
    ) -> R<(Hash, Vec<u8>)> {
        let rec = &self.nodes[slot as usize];
        let listed = chunked(
            self.chunked,
            rec.id,
            rec.audience,
            children,
            || self.covered_ids(slot),
            out,
        )?;
        let Value::Map(mut m) = self.record(rec, self.parent_id(rec), bigs) else {
            unreachable!("a record is a map")
        };
        m.insert(
            10,
            Value::Array(listed.into_iter().map(Hash::to_value).collect()),
        );
        let bytes = bytes_of(&Value::Map(m))?;
        Ok((Hash::of(purpose(rec.audience), &bytes), bytes))
    }

    /// The ids of [`Tree::covered`]'s children, in the same order: what chooses where their chunks end ([`cuts`]).
    fn covered_ids(&self, slot: u32) -> Vec<Id> {
        self.covered(slot)
            .into_iter()
            .map(|c| self.nodes[c as usize].id)
            .collect()
    }

    /// The children of a node that share its audience, in id order: those its hash covers.
    fn covered(&self, slot: u32) -> Vec<u32> {
        let a = self.nodes[slot as usize].audience;
        self.nodes[slot as usize]
            .children
            .iter()
            .map(|h| h.slot)
            .filter(|c| self.nodes[*c as usize].audience == a)
            .collect()
    }

    /// The hashes of a node's big fields' records ([`BIG_FIELD`]): each worked out once while the node is unchanged
    /// (`bigs`, let go when it changes). Given `out`, each record a seal has not given yet is pushed to it; without,
    /// it is kept as not given (the state hash keeps no record).
    fn bigs(&mut self, slot: u32, mut out: Option<Giving<'_>>) -> R<Bigs> {
        let rec = &self.nodes[slot as usize];
        let mut hashes = Bigs::new();
        let mut cut = Vec::new();
        for (n, v) in big_fields(rec, self.apart) {
            if self.cut {
                let kept = self.cuts.get(&slot).and_then(|c| c.get(&n));
                let hash = match kept.and_then(Kept::hash) {
                    Some(h) => Some(h),
                    None => match blocks::squares(n, v) {
                        Some(at) => {
                            let kept = self.cuts.entry(slot).or_default().entry(n).or_default();
                            Some(kept.cut(of(rec, n), v, &at)?)
                        }
                        None => None,
                    },
                };
                if let Some(h) = hash {
                    cut.push(n);
                    hashes.insert(n, h);
                    continue;
                }
            }
            let kept = self.bigs.entry(slot).or_default();
            match kept.get(&n) {
                Some(b) if b.given || out.is_none() => {
                    hashes.insert(n, b.hash);
                }
                _ => {
                    let (h, bytes) = field_record(rec, n, v)?;
                    let given = out.is_some();
                    if let Some((o, ids)) = out.as_mut() {
                        o.push((h, bytes));
                        ids.push((rec.id, n));
                    }
                    kept.insert(n, Big { hash: h, given });
                    hashes.insert(n, h);
                }
            }
        }
        if let (Some(kept), Some((nodes, ids))) = (self.cuts.get_mut(&slot), out) {
            let mut to = blocks::Giving {
                nodes,
                ids,
                gone: &mut self.gone,
            };
            let ended: Vec<u64> = kept.keys().filter(|n| !cut.contains(n)).copied().collect();
            for n in ended {
                if let Some(k) = kept.remove(&n) {
                    k.end(&mut to);
                }
            }
            for k in kept.values_mut() {
                k.give(&mut to);
            }
        }
        Ok(hashes)
    }

    /// The node's hash, worked out again (with its marked children first) if it is marked.
    fn seal_node(
        &mut self,
        slot: u32,
        out: &mut Vec<(Hash, Vec<u8>)>,
        ids: &mut Vec<(Id, u64)>,
    ) -> R<Hash> {
        if let Some(h) = self.nodes[slot as usize].hash {
            return Ok(h);
        }
        let mut hashes = Vec::new();
        for c in self.covered(slot) {
            hashes.push(self.seal_node(c, out, ids)?);
        }
        let bigs = self.bigs(slot, Some((&mut *out, &mut *ids)))?;
        let (h, bytes) = self.node_record(slot, hashes, &bigs, Some((&mut *out, &mut *ids)))?;
        let rec = &mut self.nodes[slot as usize];
        (rec.hash, rec.state) = (Some(h), Some(h));
        out.push((h, bytes));
        ids.push((rec.id, 0));
        Ok(h)
    }

    /// The node's hash for the state hash: as `seal_node`, by its own mark, keeping no record. The record's bytes are
    /// its head ([`Tree::head`]) then its children's hashes; a large head is kept (`heads`) while only nodes below it
    /// change, so a node such as the ground, with megabytes of fields, takes only its children's hashes again.
    fn state_node(&mut self, slot: u32) -> R<Hash> {
        if let Some(h) = self.nodes[slot as usize].state {
            return Ok(h);
        }
        let covered = self.covered(slot);
        let mut hashes = Vec::with_capacity(covered.len());
        for c in covered {
            hashes.push(self.state_node(c)?);
        }
        let rec = &self.nodes[slot as usize];
        let listed = chunked(
            self.chunked,
            rec.id,
            rec.audience,
            hashes,
            || self.covered_ids(slot),
            None,
        )?;
        // The children's array as `bytes_of` writes it (each hash a byte string of 34), written straight from the
        // hashes: a node such as the ground has thousands of children, and one walking Soul rehashes it every tick.
        let mut children = crate::encode::head(4, listed.len() as u64);
        children.reserve(listed.len() * 36);
        for h in listed {
            children.extend([0x58, 34, crate::ids::SHA2_256, 32]);
            children.extend(h.digest());
        }
        let mut sha = match self.heads.get(&slot) {
            Some(head) => head.clone(),
            None => self.head(slot)?,
        };
        sha.update(&children);
        let h = Hash::of_taken(sha);
        self.nodes[slot as usize].state = Some(h);
        self.rehashed += 1;
        Ok(h)
    }

    /// A node's record up to its children, field 10's key included, taken by SHA-256 after its audience's label:
    /// [`Tree::node_record`]'s bytes are these, then the children's array, since field 10 is the record's last. Kept
    /// in `heads` when it is [`HEAD_KEPT`] bytes or more, until the node itself changes (`touch`).
    fn head(&mut self, slot: u32) -> R<Sha256> {
        let bigs = self.bigs(slot, None)?;
        let rec = &self.nodes[slot as usize];
        let Value::Map(mut m) = self.record(rec, self.parent_id(rec), &bigs) else {
            unreachable!("a record is a map")
        };
        m.insert(10, Value::Array(Vec::new()));
        let mut bytes = bytes_of(&Value::Map(m))?;
        // The empty array, one byte, ends the record: what is before it is the head.
        debug_assert_eq!(bytes.last(), Some(&0x80));
        bytes.pop();
        let mut sha = Hash::taking(purpose(rec.audience));
        sha.update(&bytes);
        if bytes.len() >= HEAD_KEPT {
            self.heads.insert(slot, sha.clone());
        }
        Ok(sha)
    }

    /// Chunks its child lists past [`CHUNK`] or not ([`CHUNKED`] at the start): every node is hashed again at the
    /// next seal and state hash.
    pub fn chunk_children(&mut self, on: bool) {
        if self.chunked == on {
            return;
        }
        self.chunked = on;
        for i in 0..self.nodes.len() {
            let rec = &mut self.nodes[i];
            (rec.hash, rec.state) = (None, None);
        }
        self.kept = None;
    }

    /// Holds a node's fields of [`FIELD_APART`] bytes or more apart or not ([`FIELDS_APART`] at the start): every
    /// node is hashed again at the next seal and state hash.
    pub fn hold_fields_apart(&mut self, on: bool) {
        if self.apart == on {
            return;
        }
        self.apart = on;
        for i in 0..self.nodes.len() {
            let rec = &mut self.nodes[i];
            (rec.hash, rec.state) = (None, None);
        }
        self.heads.clear();
        self.bigs.clear();
        self.kept = None;
    }

    /// Whether the world this is a copy of keeps a field of tiles in blocks: it was made so, as its header says
    /// ([`Header::tiles_in_blocks`]), or was turned since, as its root does ([`blocks::F_IN_BLOCKS`]).
    pub fn tiles_in_blocks(&self, header: &Header) -> bool {
        header.tiles_in_blocks() || blocks::marked(&self.nodes[self.root as usize].fields)
    }

    /// Cuts a field of tiles into blocks or not. Every part applied sets it as its world says
    /// ([`Tree::tiles_in_blocks`]), before it and after it, so every copy of a world has the form the world has, whatever
    /// the copy began from. A tree read back from a checkpoint that holds such a field knows it already, and one that
    /// holds none has the same hashes in either form, so a world changes nothing here but at the entry that turns it.
    /// Where a field does change its form, its node and those over it are hashed again.
    pub fn cut_fields(&mut self, on: bool) {
        if self.cut == on {
            return;
        }
        self.cut = on;
        let (mut nodes, mut ids) = (Vec::new(), Vec::new());
        for kept in self.cuts.drain().flat_map(|(_, c)| c.into_values()) {
            kept.end(&mut blocks::Giving {
                nodes: &mut nodes,
                ids: &mut ids,
                gone: &mut self.gone,
            });
        }
        let holds = |rec: &NodeRec| rec.fields.iter().any(|(n, v)| blocks::in_blocks(*n, v));
        let with: Vec<u32> = (0..)
            .zip(self.nodes.iter())
            .filter(|(_, rec)| holds(rec))
            .map(|(slot, _)| slot)
            .collect();
        if with.is_empty() {
            return;
        }
        for slot in with {
            self.touch(slot);
        }
        self.kept = None;
    }

    /// Whether a field of tiles is cut into blocks here ([`Tree::cut_fields`]).
    pub fn cuts_fields(&self) -> bool {
        self.cut
    }

    /// Whether this tree keeps the field `n`, being `v`, in blocks: it cuts them, and the field is one of tiles.
    pub fn keeps_in_blocks(&self, n: u64, v: &Value) -> bool {
        self.cut && blocks::in_blocks(n, v)
    }

    /// The hash of the record that names all of the node's field `n` as it is now, where the tree keeps that field in
    /// blocks ([`Tree::keeps_in_blocks`]); none for any other. The value alone decides it, never when the tree was last
    /// sealed: the blocks no change touched since are taken as they were cut, the others are cut here, and nothing of
    /// that is kept.
    pub fn blocks_hash(&self, h: super::Handle, n: u64) -> Option<Hash> {
        let rec = self.rec(h).filter(|_| self.cut)?;
        let v = rec.fields.get(&n)?;
        let kept = self.cuts.get(&h.slot).and_then(|c| c.get(&n));
        if let Some(hash) = kept.and_then(Kept::hash) {
            return Some(hash);
        }
        let at = blocks::squares(n, v)?;
        let mut now = kept.map(Kept::names).unwrap_or_default();
        now.cut(of(rec, n), v, &at).ok()
    }

    /// The rows, and the length when it changes, that make `to` of the field `n`, now `now`
    /// ([`crate::edit::changed_to`]). A length is written only for a field in blocks: a build from before them reads
    /// neither, and a world made before them is one it must be able to go on with. There a field that grows or shrinks is
    /// set whole, as it always was.
    pub fn changed_to(&self, n: u64, now: &Value, to: &Value) -> Option<(Vec<Value>, Option<u64>)> {
        crate::edit::changed_to(now, to)
            .filter(|(_, len)| len.is_none() || self.keeps_in_blocks(n, now))
    }

    /// The changes of rows, each with the length it leaves where it changes one, that make `to` of the field `n`, now
    /// `now`: one ([`Tree::changed_to`]), or where rows go from among others or come back between them, the field cut to
    /// the rows before the first of those and what follows laid on again. None when it is to be set whole.
    #[allow(clippy::type_complexity)]
    pub fn rows_to(
        &self,
        n: u64,
        now: &Value,
        to: &Value,
    ) -> Option<Vec<(Vec<Value>, Option<u64>)>> {
        if let Some(one) = self.changed_to(n, now, to) {
            return Some(vec![one]);
        }
        let (first, rest) = crate::edit::rows_shared(now, to)
            .filter(|(_, rest)| !rest.is_empty() && self.keeps_in_blocks(n, now))?;
        let len = (first + rest.len()) as u64;
        let cut = (Vec::new(), Some(first as u64));
        Some(vec![cut, (rest.to_vec(), Some(len))])
    }

    /// [`Tree::changed_to`] of the field `n`, now `now`, and what a rows operation's `rows` make of it, without making
    /// the field anew ([`crate::edit::rows_changed`]); no rows when they leave it as it is.
    pub fn rows_changed(
        &self,
        n: u64,
        now: &Value,
        rows: &[Value],
    ) -> Option<(Vec<Value>, Option<u64>)> {
        crate::edit::rows_changed(now, rows)
            .filter(|(_, len)| len.is_none() || self.keeps_in_blocks(n, now))
    }

    /// [`Tree::changed_to`] from the field `n` as rows changes alone left it, `now`, back to what it was, comparing only
    /// the rows they wrote ([`crate::edit::rows_undone`]); no rows and no length when nothing differs.
    pub fn rows_undone(
        &self,
        n: u64,
        now: &Value,
        was: &Value,
        written: &[&Value],
    ) -> Option<(Vec<Value>, Option<u64>)> {
        crate::edit::rows_undone(now, was, written)
            .filter(|(_, len)| len.is_none() || self.keeps_in_blocks(n, now))
    }

    /// Nodes [`Tree::state_hashes`] has hashed again since the tree was built: a measure of its work.
    pub fn rehashed(&self) -> u64 {
        self.rehashed
    }

    /// Nodes whose head [`Tree::state_hashes`] keeps now: a measure.
    pub fn heads_kept(&self) -> usize {
        self.heads.len()
    }

    /// The node's big fields' records worked out whole ([`BIG_FIELD`]), reading and keeping nothing: under its number
    /// the record key 0 names, under a key of its own each block and index below it (`blocks`).
    fn whole_bigs(&self, slot: u32) -> R<Vec<(u64, Hash, Vec<u8>)>> {
        let rec = &self.nodes[slot as usize];
        let mut out = Vec::new();
        for (n, v) in big_fields(rec, self.apart) {
            if self.cut
                && let Some(all) = blocks::records(of(rec, n), v)?
            {
                out.extend(all);
                continue;
            }
            let (h, b) = field_record(rec, n, v)?;
            out.push((n, h, b));
        }
        Ok(out)
    }

    /// The node's hash worked out whole, reading and writing no mark.
    fn whole_node(&self, slot: u32) -> R<Hash> {
        let mut hashes = Vec::new();
        for c in self.covered(slot) {
            hashes.push(self.whole_node(c)?);
        }
        let bigs = self
            .whole_bigs(slot)?
            .into_iter()
            .filter(|(n, ..)| *n < BLOCK_KEY)
            .map(|(n, h, _)| (n, h))
            .collect();
        Ok(self.node_record(slot, hashes, &bigs, None)?.0)
    }

    /// Each audience's tops (by slot, in id order), loose links, timers and flights: a scan without hashing.
    fn scan(&self) -> Scan {
        let mut ids: BTreeMap<Audience, BTreeMap<Id, u32>> = BTreeMap::new();
        ids.entry(Audience::Everyone).or_default();
        for (slot, rec) in self.nodes.iter().enumerate() {
            if rec.life != Life::Live {
                continue;
            }
            if rec.parent == NONE || self.nodes[rec.parent as usize].audience != rec.audience {
                ids.entry(rec.audience)
                    .or_default()
                    .insert(rec.id, slot as u32);
            }
        }
        let tops: BTreeMap<Audience, Vec<u32>> = ids
            .into_iter()
            .map(|(a, by)| (a, by.into_values().collect()))
            .collect();
        let mut loose: BTreeMap<Audience, BTreeMap<Id, Value>> = BTreeMap::new();
        for (id, l) in self.links.iter() {
            let owner = self
                .by_id
                .get(&l.owning())
                .map(|s| &self.nodes[*s as usize]);
            if owner.is_none_or(|o| o.life != Life::Live || o.audience != l.audience) {
                loose
                    .entry(l.audience)
                    .or_default()
                    .insert(*id, link_value(&self.names, l));
            }
        }
        let mut timers: BTreeMap<Audience, Vec<Value>> = BTreeMap::new();
        for (id, t) in self.timers.iter() {
            let a = self
                .by_id
                .get(&t.node)
                .map_or(Audience::Everyone, |s| self.nodes[*s as usize].audience);
            let v = Value::Map(BTreeMap::from([
                (1, t.node.to_value()),
                (2, int(t.due)),
                (3, Value::Text(t.name.clone())),
            ]));
            timers.entry(a).or_default().push(pair(*id, v));
        }
        let mut flights: BTreeMap<Audience, Vec<Value>> = BTreeMap::new();
        for (id, f) in self.in_flight.iter() {
            let a = self.nodes[f.root as usize].audience;
            flights
                .entry(a)
                .or_default()
                .push(pair(*id, self.flight_value(f)));
        }
        let all = tops
            .keys()
            .chain(loose.keys())
            .chain(timers.keys())
            .chain(flights.keys())
            .copied()
            .collect();
        Scan {
            all,
            tops,
            loose,
            timers,
            flights,
        }
    }

    /// Each audience's record and state hash, the public one first, from a scan and each audience's tops' hashes.
    fn audiences(
        &self,
        mut scan: Scan,
        mut tops: BTreeMap<Audience, Vec<Value>>,
    ) -> R<Vec<(Audience, Hash, Vec<u8>)>> {
        let mut audiences = Vec::new();
        for a in std::mem::take(&mut scan.all) {
            let mut m = BTreeMap::from([
                (1, audience_value(a)),
                (2, Value::Array(tops.remove(&a).unwrap_or_default())),
                (
                    3,
                    Value::Array(
                        scan.loose
                            .remove(&a)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(id, v)| pair(id, v))
                            .collect(),
                    ),
                ),
                (4, Value::Array(scan.timers.remove(&a).unwrap_or_default())),
                (5, Value::Array(scan.flights.remove(&a).unwrap_or_default())),
            ]);
            if a == Audience::Everyone {
                m.insert(6, Value::Uint(self.next));
                m.insert(
                    7,
                    Value::Array(self.arrived.iter().map(|i| i.to_value()).collect()),
                );
                m.insert(
                    8,
                    Value::Array(self.time.iter().map(|t| t.to_value()).collect()),
                );
            }
            let bytes = bytes_of(&Value::Map(m))?;
            audiences.push((a, Hash::of(purpose(a), &bytes), bytes));
        }
        Ok(audiences)
    }

    /// Hashes every marked node and lists each audience's record: on the clock thread, between ticks.
    pub fn seal(&mut self) -> R<Sealed> {
        let scan = self.scan();
        let (mut nodes, mut ids) = (Vec::new(), Vec::new());
        let mut tops = BTreeMap::new();
        for (a, slots) in &scan.tops {
            let mut hashes = Vec::with_capacity(slots.len());
            for slot in slots {
                hashes.push(self.seal_node(*slot, &mut nodes, &mut ids)?.to_value());
            }
            tops.insert(*a, hashes);
        }
        let audiences = self.audiences(scan, tops)?;
        let hashes = audiences.iter().map(|(a, h, _)| (*a, *h)).collect();
        self.kept = Some((self.changes, hashes));
        Ok(Sealed {
            nodes,
            ids,
            gone: std::mem::take(&mut self.gone),
            audiences,
        })
    }

    /// Each audience's state hash, the public one first: the hashes [`Tree::seal`] gives, worked out again only for
    /// the nodes changed since the last time and their ancestors (K20, #3395), plus a scan of the tops, loose links,
    /// timers and flights. A tree no part has touched since gives the same hashes unhashed. It writes no record and
    /// leaves the next seal's work as it was.
    pub fn state_hashes(&mut self) -> R<Vec<(Audience, Hash)>> {
        if let Some((at, h)) = &self.kept
            && *at == self.changes
        {
            return Ok(h.clone());
        }
        let scan = self.scan();
        let mut tops = BTreeMap::new();
        for (a, slots) in &scan.tops {
            let mut hashes = Vec::with_capacity(slots.len());
            for slot in slots {
                hashes.push(self.state_node(*slot)?.to_value());
            }
            tops.insert(*a, hashes);
        }
        let hashes: Vec<(Audience, Hash)> = self
            .audiences(scan, tops)?
            .into_iter()
            .map(|(a, h, _)| (a, h))
            .collect();
        self.kept = Some((self.changes, hashes.clone()));
        Ok(hashes)
    }

    /// [`Tree::state_hashes`] worked out whole: every node hashed, no mark read or written. For tests and checks.
    pub fn state_hashes_whole(&self) -> R<Vec<(Audience, Hash)>> {
        let scan = self.scan();
        let mut tops = BTreeMap::new();
        for (a, slots) in &scan.tops {
            let mut hashes = Vec::with_capacity(slots.len());
            for slot in slots {
                hashes.push(self.whole_node(*slot)?.to_value());
            }
            tops.insert(*a, hashes);
        }
        Ok(self
            .audiences(scan, tops)?
            .into_iter()
            .map(|(a, h, _)| (a, h))
            .collect())
    }

    /// Every node's record and each audience's record, worked out whole, reading and writing no mark (#3833): what
    /// [`Tree::unseal`] reads a tree back from, without the records an earlier seal already gave.
    pub fn seal_whole(&self) -> R<Sealed> {
        let scan = self.scan();
        let (mut nodes, mut ids) = (Vec::new(), Vec::new());
        let mut tops = BTreeMap::new();
        for (a, slots) in &scan.tops {
            let mut hashes = Vec::with_capacity(slots.len());
            for slot in slots {
                hashes.push(self.whole_record(*slot, &mut nodes, &mut ids)?.to_value());
            }
            tops.insert(*a, hashes);
        }
        let audiences = self.audiences(scan, tops)?;
        Ok(Sealed {
            nodes,
            ids,
            gone: Vec::new(),
            audiences,
        })
    }

    fn whole_record(
        &self,
        slot: u32,
        out: &mut Vec<(Hash, Vec<u8>)>,
        ids: &mut Vec<(Id, u64)>,
    ) -> R<Hash> {
        let mut hashes = Vec::new();
        for c in self.covered(slot) {
            hashes.push(self.whole_record(c, out, ids)?);
        }
        let id = self.nodes[slot as usize].id;
        let mut bigs = Bigs::new();
        for (n, h, bytes) in self.whole_bigs(slot)? {
            out.push((h, bytes));
            ids.push((id, n));
            if n < BLOCK_KEY {
                bigs.insert(n, h);
            }
        }
        let (h, bytes) = self.node_record(slot, hashes, &bigs, Some((&mut *out, &mut *ids)))?;
        out.push((h, bytes));
        ids.push((id, 0));
        Ok(h)
    }

    /// No change waits for a seal: the root holds its sealed hash, so every node does (a change marks its ancestors).
    pub fn sealed(&self) -> bool {
        self.nodes[self.root as usize].hash.is_some()
    }

    /// `{1: root, 2: lineage, 3: zone, 4: pose, 5: [node record, ...], 6: [[id, link], ...]}`, nodes and links in
    /// id order, the root's record naming the node it left as its parent.
    fn flight_value(&self, f: &Away) -> Value {
        let mut nodes: Vec<(Id, Value)> = f
            .nodes
            .iter()
            .map(|s| {
                let r = &self.nodes[*s as usize];
                let parent = if *s == f.root {
                    Some(f.from)
                } else {
                    self.parent_id(r)
                };
                (r.id, self.record(r, parent, &Bigs::new()))
            })
            .collect();
        nodes.sort_by_key(|(id, _)| *id);
        let mut links: Vec<&(Id, LinkRec)> = f.links.iter().collect();
        links.sort_by_key(|(id, _)| *id);
        Value::Map(BTreeMap::from([
            (1, self.nodes[f.root as usize].id.to_value()),
            (2, Value::Bytes(f.lineage.0.to_vec())),
            (3, f.zone.to_value()),
            (4, f.pose.to_value()),
            (5, Value::Array(nodes.into_iter().map(|(_, v)| v).collect())),
            (
                6,
                Value::Array(
                    links
                        .into_iter()
                        .map(|(id, l)| pair(*id, link_value(&self.names, l)))
                        .collect(),
                ),
            ),
        ]))
    }

    /// Reads a tree back from a checkpoint: each audience's record by its state hash, then every node from the tops
    /// down. `fetch` gives the stored bytes named by a hash (34 bytes); each is checked against the hash that named
    /// it with its audience's label (`checkpoint-hash`), so one flipped byte anywhere is refused by name.
    pub fn unseal(
        audiences: &[(Audience, Vec<u8>)],
        fetch: &mut dyn FnMut(&[u8]) -> R<Vec<u8>>,
    ) -> R<Tree> {
        let mut read = |a: Audience, h: &[u8]| -> R<(Value, Hash, Vec<u8>)> {
            let bytes = fetch(h)?;
            let hash = Hash::of(purpose(a), &bytes);
            if hash.to_bytes() != h {
                return refuse(
                    "checkpoint-hash",
                    format!("{} does not hash to its name", to_hex(h)),
                );
            }
            match decode(&bytes) {
                Ok(d) => Ok((d.value, hash, bytes)),
                Err(e) => refuse("checkpoint-record", e.to_string()),
            }
        };
        let mut nodes: Vec<NodeIn> = Vec::new();
        let mut links: BTreeMap<Id, LinkIn> = BTreeMap::new();
        let mut timers = BTreeMap::new();
        let mut flights = Vec::new();
        let mut zone = None;
        // A checkpoint written chunked is read back chunked, so its nodes' hashes stay the ones it names; one with a
        // field held apart below [`BIG_FIELD`] is read back with its fields apart (#6687), for the same reason.
        let mut chunked = false;
        let mut apart = false;
        // One that holds a field in blocks is read back so, as its world says too ([`Tree::tiles_in_blocks`]).
        let mut cut = false;
        for (a, h) in audiences {
            let mut m = map(read(*a, h)?.0)?;
            if read_audience(&take(&mut m, 1)?)? != *a {
                return refuse("checkpoint-record", "an audience's record names another");
            }
            let mut stack: Vec<Vec<u8>> = array(take(&mut m, 2)?)?
                .into_iter()
                .map(hash_bytes)
                .collect::<R<_>>()?;
            while let Some(h) = stack.pop() {
                let (v, hash, _) = read(*a, &h)?;
                // A chunk's record continues its node's children (#6675): its hashes are read as the node's were.
                if let Some(more) = chunk_in(&v, *a)? {
                    chunked = true;
                    stack.extend(more);
                    continue;
                }
                let mut fetch = |h: &[u8]| read(*a, h).map(|(v, _, bytes)| (v, bytes));
                let (v, cuts) = with_bigs(v, &mut apart, &mut fetch)?;
                cut |= !cuts.is_empty();
                let mut n = node_in(v, &mut links)?;
                n.cuts = cuts;
                if n.audience != *a {
                    return refuse(
                        "checkpoint-record",
                        format!("{} is not of its audience", show(n.id)),
                    );
                }
                stack.extend(std::mem::take(&mut n.children));
                n.hash = Some(hash);
                nodes.push(n);
            }
            for p in array(take(&mut m, 3)?)? {
                let (id, l) = link_in(p)?;
                links.insert(id, l);
            }
            for p in array(take(&mut m, 4)?)? {
                let (id, v) = id_pair(p)?;
                let mut t = map(v)?;
                let due = read_i64(&take(&mut t, 2)?)?;
                let timer = TimerState {
                    node: read_id(&take(&mut t, 1)?)?,
                    due,
                    name: text(take(&mut t, 3)?)?,
                };
                closed(&t, "a timer")?;
                timers.insert(id, timer);
            }
            for p in array(take(&mut m, 5)?)? {
                flights.push(id_pair(p)?);
            }
            if *a == Audience::Everyone {
                let next = uint(&take(&mut m, 6)?)?;
                let arrived = array(take(&mut m, 7)?)?
                    .iter()
                    .map(read_id)
                    .collect::<R<BTreeSet<_>>>()?;
                let time = array(take(&mut m, 8)?)?
                    .iter()
                    .map(|v| {
                        TimeEffect::from_value(v)
                            .or_else(|e| refuse("checkpoint-record", e.to_string()))
                    })
                    .collect::<R<Vec<_>>>()?;
                zone = Some((next, arrived, time));
            }
            closed(&m, "an audience's record")?;
        }
        let Some((next, arrived, time)) = zone else {
            return refuse("checkpoint-record", "no public record");
        };
        let mut roots = nodes.iter().filter(|n| n.parent.is_none());
        let (Some(root), None) = (roots.next(), roots.next()) else {
            return refuse("checkpoint-record", "a zone has one root");
        };
        let mut t = Tree::start(root.id, root.kind.clone());
        t.chunked |= chunked;
        t.apart |= apart;
        t.cut = cut;
        let mut hashes = Vec::new();
        t.place_all(nodes, Life::Live, &mut hashes)?;
        // #8942: flights parents first. A flight's root names the node it left, which may itself be in a flight (a cup
        // that left a body, then the body that left its room), so a flight is placed once its old parent is. #8955:
        // in one walk. Each flight waits under the id of its old parent; those whose old parent is live are placed
        // first, in transfer-id order, and each node placed lets go the flights that left it. Flights may nest
        // deeper than a tree does, since an old parent may move and leave again inside its zone. What is left
        // waiting at the end has a broken chain of old parents: one is missing, or they come back to themselves.
        let mut ready = VecDeque::new();
        let mut waiting: BTreeMap<Id, Vec<FlightIn>> = BTreeMap::new();
        for (id, f) in flights {
            let f = flight_in(id, f)?;
            if t.by_id.contains_key(&f.from) {
                ready.push_back(f);
            } else {
                waiting.entry(f.from).or_default().push(f);
            }
        }
        while let Some(f) = ready.pop_front() {
            let ids: Vec<Id> = f.nodes.iter().map(|n| n.id).collect();
            let placed = t.place_all(f.nodes, Life::Flying, &mut Vec::new())?;
            let links = f
                .links
                .into_iter()
                .map(|(lid, l)| (lid, t.link_rec(l)))
                .collect();
            let root = t.by_id[&f.root];
            t.in_flight.insert(
                f.id,
                Away {
                    root,
                    from: f.from,
                    lineage: f.lineage,
                    zone: f.zone,
                    pose: f.pose,
                    nodes: placed,
                    links,
                },
            );
            for id in ids {
                ready.extend(waiting.remove(&id).unwrap_or_default());
            }
        }
        if !waiting.is_empty() {
            return refuse("checkpoint-record", broken_chain(&waiting));
        }
        for (id, l) in links {
            let rec = t.link_rec(l);
            t.link_put(id, rec);
        }
        // souls#7956: each timer by its node too, as a timer set in a part is, so a remove after a restart drops it
        // (the index was left empty here, and every node removed after a restart left its timers behind).
        for (id, timer) in timers {
            t.timer_put(id, timer);
        }
        t.next = next;
        *t.arrived = arrived;
        *t.time = time;
        t.undo.clear();
        for (slot, h) in hashes {
            t.nodes[slot as usize].hash = Some(h);
            t.nodes[slot as usize].state = Some(h);
        }
        Ok(t)
    }

    fn link_rec(&mut self, l: LinkIn) -> LinkRec {
        LinkRec {
            ty: self.intern(&l.ty),
            ends: l.ends,
            owner: l.owner,
            audience: l.audience,
        }
    }

    /// Puts nodes read from records into the tree, parents first (the zone's root, already there, is filled in), as
    /// `life`: live nodes attached to their parents; a flight's root left detached, naming the node it left. Returns
    /// the slots placed, parents first.
    fn place_all(
        &mut self,
        nodes: Vec<NodeIn>,
        life: Life,
        hashes: &mut Vec<(u32, Hash)>,
    ) -> R<Vec<u32>> {
        let mut below: BTreeMap<Option<Id>, Vec<NodeIn>> = BTreeMap::new();
        let ids: BTreeSet<Id> = nodes.iter().map(|n| n.id).collect();
        for n in nodes {
            // A flight's root names the node it left, which is not in the flight.
            let key = n.parent.filter(|p| ids.contains(p));
            below.entry(key).or_default().push(n);
        }
        let mut order: Vec<NodeIn> = below.remove(&None).unwrap_or_default();
        let tops = order.len();
        let mut placed = Vec::new();
        let mut i = 0;
        while i < order.len() {
            let n = std::mem::replace(&mut order[i], NodeIn::empty());
            let id = n.id;
            // A flight's root stays out of the children of the node it left, flying or not (#8942).
            let detached = life == Life::Flying && i < tops;
            let slot = self.place_one(n, life, detached, hashes)?;
            placed.push(slot);
            order.extend(below.remove(&Some(id)).unwrap_or_default());
            i += 1;
        }
        if let Some(stray) = below.values().flatten().next() {
            return refuse(
                "checkpoint-record",
                format!("{} is under no node read", show(stray.id)),
            );
        }
        Ok(placed)
    }

    fn place_one(
        &mut self,
        n: NodeIn,
        life: Life,
        detached: bool,
        hashes: &mut Vec<(u32, Hash)>,
    ) -> R<u32> {
        let kind = self.intern(&n.kind);
        let root_id = self.nodes[self.root as usize].id;
        let slot = if n.id == root_id && life == Life::Live {
            let r = &mut self.nodes[self.root as usize];
            (r.kind, r.fields) = (kind, Arc::new(n.fields));
            self.root
        } else {
            let parent = n
                .parent
                .and_then(|p| self.by_id.get(&p).copied())
                .map_or_else(
                    || {
                        refuse(
                            "checkpoint-record",
                            format!("{}'s parent is missing", show(n.id)),
                        )
                    },
                    Ok,
                )?;
            let depth = self.nodes[parent as usize].depth.saturating_add(1);
            let links = self.elsewhere.remove(&n.id).unwrap_or_default();
            let slot = self.alloc(NodeRec {
                generation: 0,
                life,
                id: n.id,
                kind,
                parent,
                slot: n.slot,
                audience: n.audience,
                depth,
                children: Vec::new(),
                links,
                fields: Arc::new(n.fields),
                at: Where::Still(n.place.unwrap_or(Place {
                    position: crate::pose::Vec3::ZERO,
                    orientation: crate::pose::Quat::IDENTITY,
                    support: crate::pose::Support::None,
                })),
                hash: None,
                state: None,
            });
            if !detached {
                self.attach(slot);
            }
            if let (Some(place), Some(moved)) = (n.place, n.moved) {
                self.set_at(slot, place, Some(moved));
            }
            slot
        };
        if !n.cuts.is_empty() {
            self.cuts.insert(slot, n.cuts);
        }
        if let Some(h) = n.hash {
            hashes.push((slot, h));
        }
        Ok(slot)
    }
}

/// A flight as a record gives it: its transfer id, root and old parent (the node it left), and its nodes and links.
struct FlightIn {
    id: Id,
    root: Id,
    from: Id,
    lineage: Scope,
    zone: Id,
    pose: Pose,
    nodes: Vec<NodeIn>,
    links: BTreeMap<Id, LinkIn>,
}

/// Why the flights left `waiting` (by old parent) could not be placed, told of the one with the lowest transfer id:
/// walked up from it, the old parents end at a node no record holds, or come back to a flight already passed.
fn broken_chain(waiting: &BTreeMap<Id, Vec<FlightIn>>) -> String {
    let all = || waiting.values().flatten();
    let holder: BTreeMap<Id, &FlightIn> = all()
        .flat_map(|f| f.nodes.iter().map(move |n| (n.id, f)))
        .collect();
    let Some(mut at) = all().min_by_key(|f| f.id) else {
        return "no flight waits".into();
    };
    let mut passed = BTreeSet::new();
    loop {
        if !passed.insert(at.id) {
            return format!(
                "flight {}'s old parents come back to it: each waits for another",
                show(at.id)
            );
        }
        match holder.get(&at.from) {
            Some(f) => at = f,
            None => return format!("{}'s parent is missing", show(at.root)),
        }
    }
}

fn flight_in(id: Id, f: Value) -> R<FlightIn> {
    let mut f = map(f)?;
    let root = read_id(&take(&mut f, 1)?)?;
    let lineage: [u8; 16] = bytes(take(&mut f, 2)?)?
        .try_into()
        .or_else(|_| refuse("checkpoint-record", "a lineage is 16 bytes"))?;
    let zone = read_id(&take(&mut f, 3)?)?;
    let pose = pose(&take(&mut f, 4)?)?;
    let mut links = BTreeMap::new();
    let mut nodes = Vec::new();
    for v in array(take(&mut f, 5)?)? {
        nodes.push(node_in(v, &mut links)?);
    }
    let from = nodes
        .iter()
        .find(|n| n.id == root)
        .and_then(|n| n.parent)
        .map_or_else(
            || refuse("checkpoint-record", "a flight without its root"),
            Ok,
        )?;
    for p in array(take(&mut f, 6)?)? {
        let (lid, l) = link_in(p)?;
        links.insert(lid, l);
    }
    closed(&f, "a flight")?;
    Ok(FlightIn {
        id,
        root,
        from,
        lineage: Scope(lineage),
        zone,
        pose,
        nodes,
        links,
    })
}

/// A node as a record gives it.
struct NodeIn {
    id: Id,
    kind: Name,
    parent: Option<Id>,
    slot: Option<u64>,
    audience: Audience,
    fields: BTreeMap<u64, Value>,
    place: Option<Place>,
    moved: Option<Moved>,
    children: Vec<Vec<u8>>,
    hash: Option<Hash>,
    /// Its fields cut into blocks, as read.
    cuts: BTreeMap<u64, Kept>,
}

impl NodeIn {
    fn empty() -> NodeIn {
        NodeIn {
            id: Id::new(Scope([0; 16]), 0).expect("an id"),
            kind: Name::new("x").expect("a name"),
            parent: None,
            slot: None,
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
            place: None,
            moved: None,
            children: Vec::new(),
            hash: None,
            cuts: BTreeMap::new(),
        }
    }
}

struct LinkIn {
    ty: Name,
    ends: [Id; 2],
    owner: End,
    audience: Audience,
}

fn bad<T>(what: &str) -> R<T> {
    refuse("checkpoint-record", what.to_string())
}

fn map(v: Value) -> R<BTreeMap<u64, Value>> {
    match v {
        Value::Map(m) => Ok(m),
        _ => bad("not a map"),
    }
}

fn array(v: Value) -> R<Vec<Value>> {
    match v {
        Value::Array(a) => Ok(a),
        _ => bad("not an array"),
    }
}

fn bytes(v: Value) -> R<Vec<u8>> {
    match v {
        Value::Bytes(b) => Ok(b),
        _ => bad("not bytes"),
    }
}

fn text(v: Value) -> R<Name> {
    match v {
        Value::Text(t) => Ok(t),
        _ => bad("not text"),
    }
}

fn uint(v: &Value) -> R<u64> {
    match v {
        Value::Uint(u) => Ok(*u),
        _ => bad("not an unsigned integer"),
    }
}

fn read_i64(v: &Value) -> R<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).or_else(|_| bad("an integer out of range")),
        Value::Nint(n) => i64::try_from(*n)
            .map(|n| -1 - n)
            .or_else(|_| bad("an integer out of range")),
        _ => bad("not an integer"),
    }
}

fn take(m: &mut BTreeMap<u64, Value>, k: u64) -> R<Value> {
    m.remove(&k)
        .map_or_else(|| bad(&format!("field {k} is missing")), Ok)
}

/// A record read whole holds no key this build does not read (`checkpoint-record`): a key left in `m` once every
/// key read is taken out is refused, never dropped. A build that read a newer build's record in part would run the
/// world without what the key held, and its next checkpoint would leave it out for good (#5211: Eden's terrain).
/// A key added to any record raises the checkpoint's format (`sim::checkpoint::FORMAT`), which a rollback asks (#9726).
fn closed(m: &BTreeMap<u64, Value>, what: &str) -> R<()> {
    match m.keys().next() {
        None => Ok(()),
        Some(k) => bad(&format!(
            "{what} holds key {k}, which this build does not read"
        )),
    }
}

fn hash_bytes(v: Value) -> R<Vec<u8>> {
    let b = bytes(v)?;
    if b.len() == 34 && b[0] == crate::ids::SHA2_256 && b[1] == 32 {
        Ok(b)
    } else {
        bad("not a SHA-256 multihash")
    }
}

fn id_pair(v: Value) -> R<(Id, Value)> {
    let mut a = array(v)?;
    if a.len() != 2 {
        return bad("not [id, value]");
    }
    let v = a.pop().expect("two");
    Ok((read_id(&a[0])?, v))
}

pub(super) fn read_audience(v: &Value) -> R<Audience> {
    let Value::Map(m) = v else {
        return bad("an audience is not a map");
    };
    if let Some(k) = m.keys().find(|k| **k != 1 && **k != 2) {
        return bad(&format!(
            "an audience holds key {k}, which this build does not read"
        ));
    }
    match (m.get(&1), m.get(&2)) {
        (Some(Value::Uint(1)), None) => Ok(Audience::Everyone),
        (Some(Value::Uint(2)), Some(id)) => Ok(Audience::Of(read_id(id)?)),
        _ => bad("an audience is 1 everyone or 2 an id"),
    }
}

fn pose(v: &Value) -> R<Pose> {
    Pose::from_value(v).or_else(|e| refuse("checkpoint-record", e.name()))
}

fn link_in(v: Value) -> R<(Id, LinkIn)> {
    let (id, v) = id_pair(v)?;
    let mut m = map(v)?;
    let ends = array(take(&mut m, 2)?)?;
    let [a, b] = ends.as_slice() else {
        return bad("a link has two ends");
    };
    let l = LinkIn {
        ty: text(take(&mut m, 1)?)?,
        ends: [read_id(a)?, read_id(b)?],
        owner: match uint(&take(&mut m, 3)?)? {
            0 => End::First,
            1 => End::Second,
            _ => return bad("a link's owning end is 0 or 1"),
        },
        audience: read_audience(&take(&mut m, 4)?)?,
    };
    closed(&m, "a link")?;
    Ok((id, l))
}

/// A node's record; the links it owns go into `links`.
/// A node's record with its big fields (key 0, [`BIG_FIELD`]) read from their own records into field 6; each must be
/// its node's (`checkpoint-record`).
/// `apart` is set when one of them is smaller than [`BIG_FIELD`]: held apart by [`FIELD_APART`] (#6687). Gives the
/// fields read from blocks too, as a tree keeps them.
fn with_bigs(
    v: Value,
    apart: &mut bool,
    read: &mut blocks::Fetch<'_>,
) -> R<(Value, BTreeMap<u64, Kept>)> {
    let mut m = map(v)?;
    let mut cuts = BTreeMap::new();
    let Some(bigs) = m.remove(&0) else {
        return Ok((Value::Map(m), cuts));
    };
    let id = m.get(&1).cloned();
    let mut fields = map(take(&mut m, 6)?)?;
    for p in array(bigs)? {
        let [n, h]: [Value; 2] = array(p)?
            .try_into()
            .or_else(|_| refuse("checkpoint-record", "a big field is [field, hash]"))?;
        let n = uint(&n)?;
        let h = hash_bytes(h)?;
        let (r, bytes) = read(&h)?;
        let mut r = map(r)?;
        if blocks::is_index(&r) {
            let (Some(id), Some(a)) = (&id, m.get(&5)) else {
                return bad("a node's record without its id or its audience");
            };
            let of = Of {
                id: read_id(id)?,
                audience: read_audience(a)?,
                field: n,
            };
            let (v, kept) = blocks::read(of, (Value::Map(r), bytes), &h, read)?;
            cuts.insert(n, kept);
            fields.insert(n, v);
            continue;
        }
        if r.get(&1) != id.as_ref() {
            return refuse(
                "checkpoint-record",
                "a big field's record is another node's",
            );
        }
        let mut held = map(take(&mut r, 6)?)?;
        let v = held.remove(&n).map_or_else(
            || refuse("checkpoint-record", "a big field's record without it"),
            Ok,
        )?;
        // Its record is `{1: id, 5: audience, 6: {field: value}}` and nothing more.
        r.remove(&1);
        if r.remove(&5).as_ref() != m.get(&5) {
            return refuse(
                "checkpoint-record",
                "a big field's record is of another audience",
            );
        }
        closed(&held, "a big field's record, among its fields,")?;
        closed(&r, "a big field's record")?;
        *apart |= encoded_len(&v) < BIG_FIELD;
        fields.insert(n, v);
    }
    m.insert(6, Value::Map(fields));
    Ok((Value::Map(m), cuts))
}

/// A chunk record's hashes ([`CHUNK`]), or none when `v` is a node's record (it has an id). A chunk holds its
/// audience and its hashes and nothing more.
fn chunk_in(v: &Value, a: Audience) -> R<Option<Vec<Vec<u8>>>> {
    let Value::Map(m) = v else {
        return refuse("checkpoint-record", "not a map");
    };
    if m.contains_key(&1) {
        return Ok(None);
    }
    if m.len() != 2 || m.get(&5).map(read_audience).transpose()? != Some(a) {
        return refuse("checkpoint-record", "a chunk is {5: audience, 10: hashes}");
    }
    let Some(Value::Array(hs)) = m.get(&10) else {
        return refuse("checkpoint-record", "a chunk is {5: audience, 10: hashes}");
    };
    hs.iter()
        .cloned()
        .map(hash_bytes)
        .collect::<R<_>>()
        .map(Some)
}

fn node_in(v: Value, links: &mut BTreeMap<Id, LinkIn>) -> R<NodeIn> {
    let mut m = map(v)?;
    let mut n = NodeIn {
        id: read_id(&take(&mut m, 1)?)?,
        kind: text(take(&mut m, 2)?)?,
        parent: m.remove(&3).map(|p| read_id(&p)).transpose()?,
        slot: m.remove(&4).map(|s| uint(&s)).transpose()?,
        audience: read_audience(&take(&mut m, 5)?)?,
        fields: map(take(&mut m, 6)?)?,
        place: None,
        moved: None,
        children: Vec::new(),
        hash: None,
        cuts: BTreeMap::new(),
    };
    if let Some(p) = m.remove(&7) {
        n.place = Some(Place::of(&pose(&p)?));
    }
    if let Some(h) = m.remove(&8) {
        let h = HandOff::from_value(&h).or_else(|e| refuse("checkpoint-record", e.name()))?;
        n.place = Some(Place::of(&h.pose));
        n.moved = Some(Moved {
            at: h.at,
            linear: h.linear,
            angular: h.angular,
            owner: h.to,
        });
    }
    for p in array(take(&mut m, 9)?)? {
        let (id, l) = link_in(p)?;
        links.insert(id, l);
    }
    if let Some(c) = m.remove(&10) {
        n.children = array(c)?.into_iter().map(hash_bytes).collect::<R<_>>()?;
    }
    // A key this build does not read is refused, never dropped: a build from before #4713 read Eden's checkpoint,
    // whose ground named its terrain by key 0, left the key out, and ran and checkpointed Eden without its terrain.
    if let Some(k) = m.keys().next() {
        return refuse(
            "checkpoint-record",
            format!(
                "{} holds key {k}, which this build does not read",
                show(n.id)
            ),
        );
    }
    Ok(n)
}
