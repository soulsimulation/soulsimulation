//! Versioned observations of a canonically validated public view. This is a reader, never an engine apply path.
//! Opaque parent ids are references, not nodes. Hashes bind continuity; the canonical producer authorizes data.
use super::{Played, StreamPart, int, read_map, refuse};
use crate::effects::{
    Body, Change, Flight, Header, LinkState, NodeState, Part, Refusal, State, TransferRec, read_id,
};
use crate::encode::{Name, Value, encode};
use crate::ids::{Hash, Id, Purpose, Sha256, sha256};
use crate::pose::{HandOff, Pose};
use crate::time::{Tempo, TickRate, TimeEffect, Timeline};
use crate::world_model::{Audience, DEPTH_LIMIT, End};
use std::collections::{BTreeMap, BTreeSet};
type R<T> = Result<T, Refusal>;
/// The baseline format written now: its generation's parts carry packed contexts ([`context_with`]) and bucketed
/// digests ([`digest`], #8923). A page whose bundle does not read it reloads at the baseline
/// (`apps/web/src/v2-engine/stream-format.ts`, #4535), so it never meets a digest it cannot work out.
pub const FORMAT: u64 = 3;
/// The baseline format of a generation that gives a large ground as sheets ([`super::far`], #10197): all else as
/// [`FORMAT`], and written for no other world. Its state's tiles are `{1: 1, 2: [[sx, sz, hash, bytes], ...]}`, its
/// entries leave them out.
pub const FAR_FORMAT: u64 = 4;
/// The baseline format of packed contexts and whole-projection digests ([`whole_digest`]), before #8923: a generation
/// begun with it keeps them to its end (a world restarted onto this build goes on in its generation), and the next
/// one is [`FORMAT`]'s, with no hand-off.
pub const PACKED_FORMAT: u64 = 2;
/// The baseline format before packed contexts: a generation begun with it keeps plain contexts and whole-projection
/// digests to its end, so a page that reads only this format plays it through.
pub const PLAIN_FORMAT: u64 = 1;
/// The refusal of a baseline whose format this build does not read (#9486): a reader built before that format. A world
/// served by such a build has no viewers until it runs one that reads it (its stream stays degraded, by this name); a
/// page reloads for its new bundle before it gets here (`stream-format.ts`).
pub const UNREAD_FORMAT: &str = "public-stream-format";
/// A context record's own format, its field 1, whether it travels plain or packed.
const CONTEXT: u64 = 1;
/// A packed context's field 1: `{1: PACKED, 2: the plain context's bytes, lz-packed}`.
const PACKED: u64 = 2;

/// A baseline's format from its first bytes (canonical: a map whose first key is 1), or None when they name none.
pub fn baseline_format(b: &[u8]) -> Option<u64> {
    let (&head, rest) = b.split_first()?;
    let rest = match head {
        0xa0..=0xb7 => rest,
        0xb8 => rest.get(1..)?,
        _ => return None,
    };
    match rest {
        [0x01, v, ..] if *v < 24 => Some(u64::from(*v)),
        [0x01, 24, v, ..] => Some(u64::from(*v)),
        _ => None,
    }
}

/// A part's context (field 10), plain or packed, as its plain map.
pub fn read_context(b: &[u8]) -> R<BTreeMap<u64, Value>> {
    let m = read_map(b, "public context")?;
    if m.len() == 2 && m.get(&1) == Some(&Value::Uint(PACKED)) {
        return read_map(&super::lz::unpack(bytes(field(&m, 2)?)?)?, "public context");
    }
    Ok(m)
}
fn bad<T>(s: &str) -> R<T> {
    refuse("public-stream-record", s)
}
fn map(v: &Value) -> R<&BTreeMap<u64, Value>> {
    if let Value::Map(m) = v {
        Ok(m)
    } else {
        bad("expected a map")
    }
}
fn arr(v: &Value) -> R<&[Value]> {
    if let Value::Array(a) = v {
        Ok(a)
    } else {
        bad("expected an array")
    }
}
fn field(m: &BTreeMap<u64, Value>, k: u64) -> R<&Value> {
    m.get(&k).ok_or_else(|| Refusal {
        name: "public-stream-record",
        detail: format!("missing field {k}"),
    })
}
fn uint(v: &Value) -> R<u64> {
    if let Value::Uint(n) = v {
        Ok(*n)
    } else {
        bad("expected an unsigned integer")
    }
}
fn bytes(v: &Value) -> R<&[u8]> {
    if let Value::Bytes(b) = v {
        Ok(b)
    } else {
        bad("expected bytes")
    }
}
fn encoded(v: &Value) -> R<Vec<u8>> {
    encode(v).map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })
}
// --- The projection's digest (#8923) -----------------------------------------------------------------------------

/// How many buckets each keyed field's rows are split into, by id ([`bucket`]).
pub const BUCKETS: usize = 256;
/// SHA-256 of no bytes: an empty bucket's hash.
const EMPTY: [u8; 32] = [
    0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9, 0x24,
    0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52, 0xb8, 0x55,
];
/// What the digest's bytes begin with: its name and format.
const DIGEST_NAME: &[u8] = b"souls/public-digest/3";
/// What the hash of a keyed field whose rows are out of id order begins with ([`digest`], #8967).
const UNORDERED_NAME: &[u8] = b"souls/public-digest/3/unordered";

/// The bucket of a keyed row, by its id: FNV-1a over the scope's 16 bytes and the counter's 8 (big-endian), its two
/// halves folded together to one byte. Ids made one after another fall in different buckets.
pub fn bucket(id: Id) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.scope().0.iter().chain(id.counter().to_be_bytes().iter()) {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let h = h ^ (h >> 32);
    ((h ^ (h >> 16) ^ (h >> 8)) & 0xff) as usize
}

/// A projection's digest (#8923), whose cost follows the rows changed: each keyed field (2, 3, 4, 6, 8, 9, in that
/// order) is split into [`BUCKETS`] buckets by id ([`bucket`]); a bucket's hash is the SHA-256 of its rows' encodings
/// (`[id, value]`, each as it stands in the projection's encoding), one after another in the order the field lists
/// them (id order); a field's hash is the SHA-256 of its 256 bucket hashes in bucket order; the digest is the SHA-256
/// of [`DIGEST_NAME`], field 1's encoding, field 7's, then the six field hashes. A producer that keeps its rows ([`Projection`]) hashes again only the buckets an effect changed; a reader
/// works it out from the whole state, as before. A projection without exactly the public fields has none.
///
/// Buckets bind the order of rows within a bucket only (#8967). A keyed field whose rows are not in strictly increasing
/// id order, which no producer makes, is hashed instead as the SHA-256 of [`UNORDERED_NAME`] then its rows' encodings
/// in the order the field lists them: its digest is never the one of the same rows in id order, and each order has its
/// own, as with the whole-projection digest.
pub fn digest(v: &Value) -> R<Vec<u8>> {
    let m = map(v)?;
    if m.len() != 8 || m.keys().any(|k| ![1, 2, 3, 4, 6, 7, 8, 9].contains(k)) {
        return bad("public projection fields");
    }
    let mut b = Buckets::new();
    for (slot, k) in KEYED.iter().enumerate() {
        b.rows(slot, field(m, *k)?)?;
    }
    Ok(b.finish(&encoded(field(m, 1)?)?, &encoded(field(m, 7)?)?))
}

/// The digest of generations begun before #8923 ([`PLAIN_FORMAT`], [`PACKED_FORMAT`]): SHA-256 of the projection's
/// whole encoding.
pub fn whole_digest(v: &Value) -> R<Vec<u8>> {
    Ok(sha256(&encoded(v)?).to_vec())
}

/// Whether a generation whose baseline names `format` has the bucketed digest ([`digest`]).
fn bucketed(format: Option<u64>) -> bool {
    matches!(format, Some(FORMAT | FAR_FORMAT))
}

/// The digest a generation whose baseline names `format` uses: [`digest`] for [`FORMAT`] and [`FAR_FORMAT`], else
/// [`whole_digest`].
pub fn digest_in(format: Option<u64>, v: &Value) -> R<Vec<u8>> {
    if bucketed(format) {
        digest(v)
    } else {
        whole_digest(v)
    }
}

/// A keyed field's hash: SHA-256 of its buckets' hashes, in bucket order.
fn field_hash(buckets: impl Iterator<Item = [u8; 32]>) -> [u8; 32] {
    let mut h = Sha256::new();
    for b in buckets {
        h.update(&b);
    }
    h.finish()
}

/// The digest's top: [`DIGEST_NAME`], field 1's and field 7's encodings, then each keyed field's hash.
fn digest_top(next: &[u8], time: &[u8], hashes: impl Iterator<Item = [u8; 32]>) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(DIGEST_NAME);
    h.update(next);
    h.update(time);
    for x in hashes {
        h.update(&x);
    }
    h.finish().to_vec()
}

/// The buckets of a projection's keyed fields, each taking its rows' encodings in order: how a whole state's
/// [`digest`] is worked out. A field whose rows are out of id order has its hash in order instead (#8967).
struct Buckets {
    buckets: Vec<Option<Sha256>>,
    buf: Vec<u8>,
    /// Each field's last id taken one row at a time ([`Buckets::row`]).
    last: [Option<Id>; KEYED.len()],
    /// The hash of each field out of id order ([`UNORDERED_NAME`]).
    unordered: [Option<[u8; 32]>; KEYED.len()],
}
impl Buckets {
    fn new() -> Buckets {
        Buckets {
            buckets: (0..KEYED.len() * BUCKETS).map(|_| None).collect(),
            buf: Vec::new(),
            last: [None; KEYED.len()],
            unordered: [None; KEYED.len()],
        }
    }
    /// The row of id `id` encoded as `b`, in the keyed field at `slot` of [`KEYED`]: refused unless its id is past the
    /// field's last (#8967), one comparison a row. Rows given one at a time come from a state in id order.
    fn row(&mut self, slot: usize, id: Id, b: &[u8]) -> R<()> {
        if self.last[slot].replace(id).is_some_and(|last| last >= id) {
            return bad("keyed rows out of id order");
        }
        self.buckets[slot * BUCKETS + bucket(id)]
            .get_or_insert_with(Sha256::new)
            .update(b);
        Ok(())
    }
    /// Each row of the keyed field `v`, at `slot`: into its bucket, or, the rows out of id order (one comparison a
    /// row), all into the field's hash in order (#8967).
    fn rows(&mut self, slot: usize, v: &Value) -> R<()> {
        let rows = arr(v)?;
        let mut previous = None;
        let mut ordered = true;
        for row in rows {
            let (id, _) = id_value(row)?;
            ordered &= previous.is_none_or(|p| p < id);
            previous = Some(id);
        }
        let mut whole = (!ordered).then(|| {
            let mut h = Sha256::new();
            h.update(UNORDERED_NAME);
            h
        });
        let mut buf = std::mem::take(&mut self.buf);
        for row in rows {
            buf.clear();
            // Two containers down, as a row stands in the projection.
            crate::encode::encode_into(&mut buf, row, 2).map_err(|e| Refusal {
                name: "encoding",
                detail: e.to_string(),
            })?;
            match &mut whole {
                Some(h) => h.update(&buf),
                None => self.row(slot, id_value(row)?.0, &buf)?,
            }
        }
        self.buf = buf;
        self.unordered[slot] = whole.map(Sha256::finish);
        Ok(())
    }
    fn finish(self, next: &[u8], time: &[u8]) -> Vec<u8> {
        let mut buckets = self
            .buckets
            .into_iter()
            .map(|h| h.map_or(EMPTY, Sha256::finish));
        let fields: Vec<[u8; 32]> = (0..KEYED.len())
            .map(|slot| {
                let ordered = field_hash(buckets.by_ref().take(BUCKETS));
                self.unordered[slot].unwrap_or(ordered)
            })
            .collect();
        digest_top(next, time, fields.into_iter())
    }
}
fn pairs(v: &Value) -> R<BTreeMap<Id, Value>> {
    Ok(pair_refs(v)?
        .into_iter()
        .map(|(id, v)| (id, v.clone()))
        .collect())
}
/// [`pairs`] with each value read in place, not copied (#6011): the same ids and the same refusals.
fn pair_refs(v: &Value) -> R<BTreeMap<Id, &Value>> {
    let mut out = BTreeMap::new();
    for p in arr(v)? {
        let p = arr(p)?;
        if p.len() != 2 {
            return bad("expected an id/value pair");
        };
        let id = read_id(&p[0])?;
        if out.insert(id, &p[1]).is_some() {
            return bad("duplicate id");
        }
    }
    Ok(out)
}
/// Whether `rows` are `[id, value]` pairs in strictly increasing id order (#6011): then they are, in order, what
/// [`pairs`] reads from them, and can be walked in place. Any other list is left to `pairs`, which refuses it as before.
fn in_id_order(rows: &[Value]) -> bool {
    #[cfg(test)]
    if legacy::on() {
        return false;
    }
    let mut previous = None;
    for row in rows {
        let Ok((id, _)) = id_value(row) else {
            return false;
        };
        if previous.is_some_and(|p| p >= id) {
            return false;
        }
        previous = Some(id);
    }
    true
}
/// A row `[id, value]`, read.
fn id_value(row: &Value) -> R<(Id, &Value)> {
    match arr(row)? {
        [id, v] => Ok((read_id(id)?, v)),
        _ => bad("expected an id/value pair"),
    }
}
/// Test only: `in_id_order` answers no, so every list takes the path through `pairs` the player took before #6011.
#[cfg(test)]
#[path = "public/legacy_tests.rs"]
mod legacy;
fn paired(m: BTreeMap<Id, Value>) -> Value {
    Value::Array(
        m.into_iter()
            .map(|(i, v)| Value::Array(vec![i.to_value(), v]))
            .collect(),
    )
}
/// A keyed field's rows `old` with a delta's rows for it (`[id, value]` set, `[id]` removed) applied, in id order:
/// each row copied once (#6011). Rows `old` not in id order go through [`pairs`], as before, with the same refusals.
fn merged(old: &Value, delta: &Value) -> R<Value> {
    let rows = arr(old)?;
    let ordered = in_id_order(rows);
    let mut entries = if ordered {
        BTreeMap::new()
    } else {
        pairs(old)?
    };
    let mut set: BTreeMap<Id, Option<&Value>> = BTreeMap::new();
    for row in arr(delta)? {
        let row = arr(row)?;
        if !(1..=2).contains(&row.len()) {
            return bad("delta row shape");
        };
        let id = read_id(&row[0])?;
        if set.insert(id, row.get(1)).is_some() {
            return bad("duplicate delta id");
        };
        let absent = if ordered {
            row.len() == 1 && row_index(rows, id)?.is_none()
        } else if row.len() == 1 {
            entries.remove(&id).is_none()
        } else {
            entries.insert(id, row[1].clone());
            false
        };
        if absent {
            return bad("delta removes absent id");
        }
    }
    if !ordered {
        return Ok(paired(entries));
    }
    let pair = |id: Id, v: &Value| Value::Array(vec![id.to_value(), v.clone()]);
    let mut out = Vec::with_capacity(rows.len() + set.len());
    let mut set = set.into_iter().peekable();
    for row in rows {
        let (id, v) = id_value(row)?;
        while let Some((at, made)) = set.next_if(|(at, _)| *at < id) {
            // A row the old rows do not hold is set (a removal of one is refused above).
            out.extend(made.map(|v| pair(at, v)));
        }
        match set.next_if(|(at, _)| *at == id) {
            Some((_, to)) => out.extend(to.map(|v| pair(id, v))),
            None => out.push(pair(id, v)),
        }
    }
    out.extend(set.filter_map(|(at, made)| made.map(|v| pair(at, v))));
    Ok(Value::Array(out))
}
/// Only IDs already authorized in this observation's public transfer state; no private flight ledger.
pub fn flying_ids(state: &Value) -> R<BTreeSet<Id>> {
    let m = map(state)?;
    let mut ids: BTreeSet<Id> = pairs(field(m, 8)?)?.into_keys().collect();
    for flight in pairs(field(m, 4)?)?.into_values() {
        ids.extend(pairs(field(map(&flight)?, 5)?)?.into_keys());
    }
    Ok(ids)
}
fn public(a: Audience) -> bool {
    a == Audience::Everyone
}

/// Only audience-authorized state. Field5 (global arrived) is deliberately absent. Field8 holds public nodes
/// within a nonpublic flight, without that private flight's identity, root properties or destination; field9
/// preserves those public nodes' authorized owned links separately from the live query index.
pub fn project(header: &Header, state: &State) -> R<Value> {
    let Value::Map(raw) = state.to_value() else {
        unreachable!("state is a map")
    };
    let ns: BTreeMap<Id, Value> = pairs(&raw[&2])?
        .into_iter()
        .filter(|(id, _)| state.nodes.get(id).is_some_and(|n| public(n.audience)))
        .collect();
    let mut seen: BTreeSet<Id> = ns.keys().copied().collect();
    let audiences: BTreeMap<Id, Audience> = state
        .nodes
        .iter()
        .map(|(i, n)| (*i, n.audience))
        .chain(
            state
                .in_flight
                .values()
                .flat_map(|f| f.nodes.iter().map(|(i, n)| (*i, n.audience))),
        )
        .collect();
    for f in state.in_flight.values() {
        seen.extend(
            f.nodes
                .iter()
                .filter(|(_, n)| public(n.audience))
                .map(|(i, _)| *i),
        );
    }
    let links = pairs(&raw[&3])?
        .into_iter()
        .filter(|(id, _)| {
            state.links.get(id).is_some_and(|l| {
                public(l.audience)
                    && l.ends
                        .iter()
                        .all(|i| audiences.get(i).is_none_or(|a| public(*a)))
            })
        })
        .collect();
    let mut out = BTreeMap::from([
        (1, Value::Uint(state.next)),
        (2, paired(ns)),
        (3, paired(links)),
    ]);
    let mut flights = BTreeMap::new();
    let mut opaque = BTreeMap::new();
    let mut opaque_links = BTreeMap::new();
    if let Some(v) = raw.get(&4) {
        for (id, v) in pairs(v)? {
            let f = &state.in_flight[&id];
            let audience = |i: &Id| audiences.get(i).copied();
            match flight_shown(f, v, &audience)? {
                Shown::Flight(v) => {
                    flights.insert(id, v);
                }
                Shown::Opaque(nodes, links) => {
                    opaque.extend(nodes);
                    opaque_links.extend(links);
                }
            }
        }
    }
    out.insert(4, paired(flights));
    out.insert(8, paired(opaque));
    out.insert(9, paired(opaque_links));
    let timers = if let Some(v) = raw.get(&6) {
        pairs(v)?
            .into_iter()
            .filter(|(i, _)| state.timers.get(i).is_some_and(|t| seen.contains(&t.node)))
            .collect()
    } else {
        BTreeMap::new()
    };
    out.insert(6, paired(timers));
    out.insert(7, raw.get(&7).cloned().unwrap_or(Value::Array(Vec::new())));
    let value = Value::Map(out);
    validate(header, &value)?;
    Ok(value)
}

/// A flight as a public projection holds it: under field 4 whole when its root is public, else its public nodes and
/// their links among the opaque ones (fields 8 and 9).
enum Shown {
    Flight(Value),
    Opaque(BTreeMap<Id, Value>, BTreeMap<Id, Value>),
}

/// Whether a public projection shows flying node `n`.
fn flight_node_shown(n: &NodeState) -> bool {
    public(n.audience)
}

/// Whether a public projection shows link `l` of `f`: public, owned by a node it shows, and no end of another
/// audience (`audience` is an end's, as [`audience_of`] reads it).
fn flight_link_shown(
    f: &Flight,
    l: &LinkState,
    audience: &dyn Fn(&Id) -> Option<Audience>,
) -> bool {
    public(l.audience)
        && f.nodes
            .get(&l.ends[usize::from(l.owner == End::Second)])
            .is_some_and(flight_node_shown)
        && l.ends.iter().all(|i| audience(i).is_none_or(public))
}

/// `f`, whose value in the state layout is `v`, as a public projection holds it.
fn flight_shown(f: &Flight, v: Value, audience: &dyn Fn(&Id) -> Option<Audience>) -> R<Shown> {
    let mut v = map(&v)?.clone();
    let nodes = pairs(&v[&5])?
        .into_iter()
        .filter(|(i, _)| f.nodes.get(i).is_some_and(flight_node_shown))
        .collect::<BTreeMap<_, _>>();
    let links = pairs(&v[&6])?
        .into_iter()
        .filter(|(i, _)| {
            f.links
                .get(i)
                .is_some_and(|l| flight_link_shown(f, l, audience))
        })
        .collect();
    Ok(if f.nodes.get(&f.root).is_some_and(flight_node_shown) {
        v.insert(5, paired(nodes));
        v.insert(6, paired(links));
        Shown::Flight(Value::Map(v))
    } else {
        Shown::Opaque(nodes, links)
    })
}

/// The kinds a world's creator defined that a public observation can check (#3697): each named by a public
/// `souls:kind` node at the zone's root among `nodes`.
fn defined_kinds<'a>(zone: Id, nodes: impl Iterator<Item = &'a NodeState>) -> BTreeSet<String> {
    use crate::kinds::defined::{is_definition, named};
    nodes
        .filter(|n| n.parent == Some(zone) && public(n.audience) && is_definition(n.kind.as_str()))
        .filter_map(|n| named(&n.fields).map(str::to_owned))
        .collect()
}

/// Whether a node's kind is pinned: by the header, as `souls:kind` itself, or by a `souls:kind` node in `defined`.
fn pinned(header: &Header, defined: &BTreeSet<String>, kind: &Name) -> bool {
    header.kinds.contains(kind)
        || crate::kinds::defined::is_definition(kind.as_str())
        || defined.contains(kind.as_str())
}

/// Each public live node of `state` a public observation cannot hold (#3697's defined kinds aside, a kind it cannot
/// check, a frame or pose it cannot read), with the refusal: what a producer leaves out rather than stop.
pub fn unplaceable(header: &Header, state: &State) -> Vec<(Id, Refusal)> {
    let live = || state.nodes.values().filter(|n| public(n.audience));
    let defined = defined_kinds(header.zone, live());
    state
        .nodes
        .iter()
        .filter(|(_, n)| public(n.audience))
        .filter_map(|(id, n)| {
            validate_node(header, &defined, *id, n)
                .err()
                .map(|e| (*id, e))
        })
        .collect()
}

fn validate_node(header: &Header, defined: &BTreeSet<String>, id: Id, n: &NodeState) -> R<()> {
    if !public(n.audience) || !pinned(header, defined, &n.kind) {
        return bad("node audience or pinned kind");
    }
    if id == header.zone {
        if n.parent.is_some() || n.place.is_some() || n.motion.is_some() || n.slot.is_some() {
            return bad("root frame");
        };
        return Ok(());
    }
    let parent = n.parent.ok_or_else(|| Refusal {
        name: "public-stream-record",
        detail: "nonroot has no parent reference".into(),
    })?;
    let mut p = map(n.place.as_ref().ok_or_else(|| Refusal {
        name: "public-stream-record",
        detail: "missing local pose".into(),
    })?)?
    .clone();
    let mut frame = vec![parent.to_value()];
    frame.extend(n.slot.map(Value::Uint));
    p.insert(1, Value::Array(frame));
    let pose = Pose::from_value(&Value::Map(p)).map_err(|e| Refusal {
        name: "public-stream-record",
        detail: e.name().into(),
    })?;
    if let Some(v) = &n.motion {
        let m = map(v)?;
        if m.len() != 4 || !(1..=4).all(|k| m.contains_key(&k)) {
            return bad("motion fields");
        }
        HandOff::from_value(&Value::Map(BTreeMap::from([
            (1, id.to_value()),
            (2, m[&1].clone()),
            (3, m[&4].clone()),
            (4, m[&4].clone()),
            (5, pose.to_value()),
            (6, m[&2].clone()),
            (7, m[&3].clone()),
        ])))
        .map_err(|e| Refusal {
            name: "public-stream-record",
            detail: e.name().into(),
        })?;
    }
    Ok(())
}
fn validate(header: &Header, value: &Value) -> R<()> {
    let m = map(value)?;
    if m.keys().any(|k| ![1, 2, 3, 4, 6, 7, 8, 9].contains(k)) || m.len() != 8 {
        return bad("public projection fields");
    }
    uint(field(m, 1)?)?;
    let nodes = pair_refs(field(m, 2)?)?;
    if !nodes.contains_key(&header.zone) {
        return bad("public root missing");
    }
    let mut all = BTreeMap::new();
    for (id, v) in &nodes {
        all.insert(*id, NodeState::read(v)?);
    }
    let defined = defined_kinds(header.zone, all.values());
    for (id, n) in &all {
        validate_node(header, &defined, *id, n)?;
    }
    let opaque = pair_refs(field(m, 8)?)?;
    for (id, v) in &opaque {
        let n = NodeState::read(v)?;
        validate_node(header, &defined, *id, &n)?;
        if all.insert(*id, n).is_some() {
            return bad("duplicate live/flying node");
        }
    }
    for (_, v) in pair_refs(field(m, 4)?)? {
        validate_flight(header, &defined, v, &mut |id, n| {
            if all.insert(id, n).is_some() {
                return bad("duplicate flight node");
            }
            Ok(())
        })?;
    }
    for n in all.values() {
        let mut parent = n.parent;
        let mut visited = BTreeSet::new();
        for _ in 0..=DEPTH_LIMIT {
            let Some(id) = parent else { break };
            if !visited.insert(id) {
                return bad("public frame cycle");
            };
            parent = all.get(&id).and_then(|n| n.parent);
            if parent.is_none() {
                break;
            }
        }
        if parent.is_some() {
            return bad("public frame depth");
        }
    }
    for (_, v) in pair_refs(field(m, 3)?)? {
        let l = LinkState::read(v)?;
        if !public(l.audience) || !nodes.contains_key(&l.ends[usize::from(l.owner == End::Second)])
        {
            return bad("private link or missing live owner");
        }
    }
    for (_, v) in pair_refs(field(m, 9)?)? {
        let l = LinkState::read(v)?;
        if !public(l.audience) || !opaque.contains_key(&l.ends[usize::from(l.owner == End::Second)])
        {
            return bad("private flying link or missing public owner");
        }
    }
    for (_, v) in pair_refs(field(m, 6)?)? {
        let t = map(v)?;
        if t.len() != 3 || !all.contains_key(&read_id(field(t, 1)?)?) {
            return bad("timer owner");
        };
        super::read_int(t.get(&2), "timer due")?;
        if !matches!(t.get(&3), Some(Value::Text(_))) {
            return bad("timer name");
        }
    }
    validate_times(field(m, 7)?)
}

/// Checks one flight of a public projection's field 4, handing `each` its nodes, read, in turn.
fn validate_flight(
    header: &Header,
    defined: &BTreeSet<String>,
    v: &Value,
    each: &mut dyn FnMut(Id, NodeState) -> R<()>,
) -> R<()> {
    let f = map(v)?;
    if f.len() != 6 {
        return bad("flight fields");
    };
    let root = read_id(field(f, 1)?)?;
    let lineage = bytes(field(f, 2)?)?;
    if lineage.len() != 16 {
        return bad("flight lineage");
    };
    read_id(field(f, 3)?)?;
    Pose::from_value(field(f, 4)?).map_err(|e| Refusal {
        name: "public-stream-record",
        detail: e.name().into(),
    })?;
    let ns = pair_refs(field(f, 5)?)?;
    if !ns.contains_key(&root) {
        return bad("public flight root missing");
    };
    for (id, v) in &ns {
        let n = NodeState::read(v)?;
        validate_node(header, defined, *id, &n)?;
        each(*id, n)?;
    }
    for (_, v) in pair_refs(field(f, 6)?)? {
        let l = LinkState::read(v)?;
        if !public(l.audience) || !ns.contains_key(&l.ends[usize::from(l.owner == End::Second)]) {
            return bad("private flight link or missing public owner");
        }
    }
    Ok(())
}

/// A projection's time effects (field 7): each read, and the mappings among them a timeline.
fn validate_times(v: &Value) -> R<()> {
    let times = arr(v)?
        .iter()
        .map(TimeEffect::from_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| Refusal {
            name: "public-stream-record",
            detail: e.to_string(),
        })?;
    let error = |e: crate::time::TimeRefusal| Refusal {
        name: "public-stream-record",
        detail: e.name().into(),
    };
    if let Some(first) = times.iter().find_map(|t| {
        if let TimeEffect::Mapping(m) = t {
            Some(*m)
        } else {
            None
        }
    }) {
        let mut line = Timeline::start(
            first,
            TickRate::new(0, 0, 20).map_err(error)?,
            Tempo::per_minute(0, 0, 120).map_err(error)?,
        )
        .map_err(error)?;
        for t in times
            .iter()
            .filter_map(|t| {
                if let TimeEffect::Mapping(m) = t {
                    Some(*m)
                } else {
                    None
                }
            })
            .skip(1)
        {
            line.apply(TimeEffect::Mapping(t), t.world_us)
                .map_err(error)?;
        }
    }
    Ok(())
}

pub fn baseline(header: &Header, state: &State, record: u64) -> R<Vec<u8>> {
    baseline_from_projection(header, &project(header, state)?, record)
}
/// The baseline `{1: format, 2: header hash, 3: state, 4: record}` of `state`, which is read in place, never copied;
/// refused unless a reader takes it.
pub fn baseline_from_projection(header: &Header, state: &Value, record: u64) -> R<Vec<u8>> {
    baseline_in(FORMAT, header, state, record)
}
/// [`baseline_from_projection`] in a format of its own: [`FAR_FORMAT`] for a state that holds sheets.
pub fn baseline_in(format: u64, header: &Header, state: &Value, record: u64) -> R<Vec<u8>> {
    use crate::encode::{encode_into, head};
    validate(header, state)?;
    let mut out = head(5, 4);
    for (k, v) in [
        (1, &Value::Uint(format)),
        (2, &Value::Bytes(header.hash().to_bytes())),
        (3, state),
        (4, &Value::Uint(record)),
    ] {
        out.extend(head(0, k));
        encode_into(&mut out, v, 1).map_err(|e| Refusal {
            name: "encoding",
            detail: e.to_string(),
        })?;
    }
    Ok(out)
}
/// Integrity-bound observation, computed only after the producer canonically applied a whole source part.
/// The delta replaces only changed top-level projection fields; no historical effects are manufactured.
/// Audience-validated public observation delta, shared by stream and history readers.
pub fn observation_delta(header: &Header, before: &Value, after: &Value) -> R<Value> {
    validate(header, before)?;
    validate(header, after)?;
    let old = map(before)?;
    let new = map(after)?;
    let mut delta = BTreeMap::new();
    for (k, v) in new.iter().filter(|(k, v)| old.get(k) != Some(v)) {
        if [2, 3, 4, 6, 8, 9].contains(k) {
            let a = pairs(&old[k])?;
            let b = pairs(v)?;
            let ids: BTreeSet<Id> = a.keys().chain(b.keys()).copied().collect();
            let rows = ids
                .into_iter()
                .filter(|i| a.get(i) != b.get(i))
                .map(|i| {
                    let mut row = vec![i.to_value()];
                    row.extend(b.get(&i).cloned());
                    Value::Array(row)
                })
                .collect();
            delta.insert(*k, Value::Array(rows));
        } else {
            delta.insert(*k, v.clone());
        }
    }
    Ok(Value::Map(delta))
}

/// Check an existing authorized projection without exposing the private canonical state.
pub fn validate_projection(header: &Header, value: &Value) -> R<()> {
    validate(header, value)
}

/// Apply exactly the existing public per-id delta rules, atomically, for an integrity-bound observation.
pub fn apply_observation(header: &Header, before: &Value, delta: &Value) -> R<Value> {
    validate(header, before)?;
    applied(header, before, delta)
}

/// [`apply_observation`] on a state already checked; the state it gives is checked whole.
fn applied(header: &Header, before: &Value, delta: &Value) -> R<Value> {
    let mut next = map(before)?.clone();
    for (k, v) in map(delta)? {
        if [2, 3, 4, 6, 8, 9].contains(k) {
            let mut entries = pairs(field(&next, *k)?)?;
            let mut ids = BTreeSet::new();
            for row in arr(v)? {
                let row = arr(row)?;
                if !(1..=2).contains(&row.len()) {
                    return bad("delta row shape");
                }
                let id = read_id(&row[0])?;
                if !ids.insert(id) {
                    return bad("duplicate delta id");
                }
                if row.len() == 1 {
                    if entries.remove(&id).is_none() {
                        return bad("delta removes absent id");
                    }
                } else {
                    entries.insert(id, row[1].clone());
                }
            }
            next.insert(*k, paired(entries));
        } else {
            next.insert(*k, v.clone());
        }
    }
    let next = Value::Map(next);
    validate(header, &next)?;
    Ok(next)
}

// --- A producer's projection, kept by rows (#5577) ----------------------------------------------------------------

/// A projection's keyed fields, in key order: each `[[id, value], ...]` in id order.
const KEYED: [u64; 6] = [2, 3, 4, 6, 8, 9];

/// What one effect may change in a public projection (#5577), read from its body and the state before it: the nodes
/// it writes (and of them the ones it makes), the links and timers it sets or clears, the flights it starts or ends,
/// and whether it adds time effects. An effect that takes nodes out or moves a subtree (#8908) also names, from the
/// state before it, every node it takes or brings back, the links they own or that end at them, the timers on them and
/// the flights holding a link to them; it is `aloft`, so each node and link is also looked for in flight.
pub struct Touched {
    nodes: BTreeSet<Id>,
    made: BTreeSet<Id>,
    links: BTreeSet<Id>,
    timers: BTreeSet<Id>,
    flights: BTreeSet<Id>,
    time: bool,
    aloft: bool,
}

impl Touched {
    /// `flight`, which the effect starts or ends, with its nodes and links.
    fn flight(&mut self, id: Id, f: &Flight) {
        self.flights.insert(id);
        self.nodes.extend(f.nodes.keys());
        self.links.extend(f.links.keys());
    }

    /// `gone`, nodes no longer anywhere after the effect, with what names them in `before`: the links at them, the
    /// flights holding such a link, and their timers. `None` for a node that defines a kind.
    fn gone(&mut self, before: &State, gone: &BTreeSet<Id>) -> Option<()> {
        let flying = |id: &Id| before.in_flight.values().find_map(|f| f.nodes.get(id));
        if gone.iter().any(|id| {
            before
                .nodes
                .get(id)
                .or_else(|| flying(id))
                .is_some_and(|n| crate::kinds::defined::is_definition(n.kind.as_str()))
        }) {
            return None;
        }
        self.nodes.extend(gone);
        self.links.extend(before.links.touching(gone));
        for (fid, f) in &before.in_flight {
            for (lid, l) in &f.links {
                if l.ends.iter().any(|e| gone.contains(e)) {
                    self.links.insert(*lid);
                    self.flights.insert(*fid);
                }
            }
        }
        self.timers.extend(
            before
                .timers
                .iter()
                .filter(|(_, t)| gone.contains(&t.node))
                .map(|(id, _)| *id),
        );
        Some(())
    }

    fn change(&mut self, before: &State, c: &Change) -> Option<()> {
        match c {
            Change::Create { node, .. } => {
                self.nodes.insert(*node);
                self.made.insert(*node);
            }
            Change::Reparent { node, .. }
            | Change::Set { node, .. }
            | Change::Rows { node, .. } => {
                self.nodes.insert(*node);
            }
            Change::Motion(m) => {
                self.nodes.insert(m.node);
            }
            Change::Link { link, .. } | Change::Unlink { link } => {
                self.links.insert(*link);
            }
            Change::Remove { node } => {
                self.aloft = true;
                self.gone(before, &before.subtree(*node).ok()?)?;
            }
        }
        Some(())
    }
}

/// What `e` may change in a public projection, read from it and from `before`, the state it applies to; `None` where
/// that cannot be told (a node that defines a kind taken out, a transfer `before` does not hold): a projection after it
/// is worked out whole.
pub fn touched(e: &crate::effects::Effect, before: &State) -> Option<Touched> {
    let mut t = Touched {
        nodes: BTreeSet::new(),
        made: BTreeSet::new(),
        links: BTreeSet::new(),
        timers: BTreeSet::new(),
        flights: BTreeSet::new(),
        time: false,
        aloft: false,
    };
    match &e.body {
        Body::Changes(cs) => {
            for c in cs {
                t.change(before, &c.change)?;
            }
        }
        Body::Transfer(r) => {
            t.aloft = true;
            let id = r.transfer();
            match r {
                // Its nodes and links are read where it flies, after it.
                TransferRec::Leave { .. } => {
                    t.flights.insert(id);
                }
                TransferRec::Arrive { .. } if before.arrived.contains(&id) => {}
                TransferRec::Arrive { carried, .. } => match before.in_flight.get(&id) {
                    // Another flight hanging from this one's nodes: the arrival may lengthen its frame chain, which
                    // only the whole projection checks.
                    Some(f)
                        if before.in_flight.iter().any(|(o, g)| {
                            *o != id
                                && g.nodes
                                    .get(&g.root)
                                    .and_then(|r| r.parent)
                                    .is_some_and(|p| f.nodes.contains_key(&p))
                        }) =>
                    {
                        return None;
                    }
                    Some(f) => t.flight(id, f),
                    None => {
                        for c in carried {
                            t.change(before, &c.change)?;
                        }
                    }
                },
                TransferRec::Return { .. } => t.flight(id, before.in_flight.get(&id)?),
                TransferRec::Settle { .. } => {
                    let f = before.in_flight.get(&id)?;
                    t.flight(id, f);
                    t.gone(before, &f.nodes.keys().copied().collect())?;
                }
            }
        }
        Body::Time(_) => t.time = true,
        Body::Timers(rs) => {
            for r in rs {
                match r {
                    crate::effects::TimerRec::Set { timer, .. }
                    | crate::effects::TimerRec::Clear { timer } => {
                        t.timers.insert(*timer);
                    }
                }
            }
        }
    }
    Some(t)
}

/// Rows of a [`Projection`] worked out again: each keyed row's encoding (`None`: no row), field 7's, field 1, and the
/// kinds the world defines when worked out whole.
pub struct Rows {
    rows: Vec<(u64, Id, Option<Vec<u8>>)>,
    time: Option<Vec<u8>>,
    next: u64,
    defined: Option<BTreeSet<String>>,
}

/// The encoding of `v` where a keyed row stands in a projection, two levels down (so it is refused as too deep
/// exactly where it would be in the whole projection's encoding).
fn row_bytes(v: Value) -> R<Vec<u8>> {
    let mut b = encoded(&Value::Array(vec![Value::Array(vec![v])]))?;
    b.drain(..2);
    Ok(b)
}
/// The encoding of `v` where field 7 stands, one level down.
fn time_bytes(v: Value) -> R<Vec<u8>> {
    let mut b = encoded(&Value::Array(vec![v]))?;
    b.drain(..1);
    Ok(b)
}
fn decoded(b: &[u8]) -> R<Value> {
    crate::encode::decode(b)
        .map(|d| d.value)
        .map_err(|e| Refusal {
            name: "encoding",
            detail: e.to_string(),
        })
}
fn pair(id: Id, v: Value) -> Value {
    Value::Array(vec![id.to_value(), v])
}
/// A node of the projection's `all` (live public nodes, then public flying nodes), as [`validate`] walks frames.
fn projected_parent(state: &State, id: Id) -> Option<Id> {
    match state.nodes.get(&id) {
        Some(n) if public(n.audience) => n.parent,
        _ => state
            .in_flight
            .values()
            .find_map(|f| f.nodes.get(&id).filter(|n| public(n.audience)))
            .and_then(|n| n.parent),
    }
}
/// Whether a public node with parent `p` passes [`validate`]'s frame walk: its chain ends within the depth.
fn chain_ends(state: &State, mut p: Option<Id>) -> bool {
    for _ in 0..=DEPTH_LIMIT {
        let Some(id) = p else { break };
        p = projected_parent(state, id);
    }
    p.is_none()
}
/// A node or flying node in the projection (its `seen`): what a timer's owner must be.
fn seen(state: &State, id: Id) -> bool {
    state.nodes.get(&id).is_some_and(|n| public(n.audience))
        || state
            .in_flight
            .values()
            .any(|f| f.nodes.get(&id).is_some_and(|n| public(n.audience)))
}
/// An id's audience as [`project`] reads it for a link's ends: a flying node's, the last flight's, over a live one's.
fn audience_of(state: &State, id: Id) -> Option<Audience> {
    state
        .in_flight
        .values()
        .rev()
        .find_map(|f| f.nodes.get(&id).map(|n| n.audience))
        .or_else(|| state.nodes.get(&id).map(|n| n.audience))
}

/// A public projection as a producer keeps it (#5577): each keyed row's encoding, so an effect works out, checks and
/// encodes only the rows it changed, and the digest hashes the kept bytes in order without encoding the projection
/// whole. It also keeps, since the last observation, each changed row as it was, so an observation's delta is read
/// from those rows alone. The bytes are [`project`]'s, [`digest`]'s and [`observation_delta`]'s.
pub struct Projection {
    next: u64,
    rows: BTreeMap<u64, Keyed>,
    time: Vec<u8>,
    defined: BTreeSet<String>,
    seen_next: u64,
    seen_rows: BTreeMap<(u64, Id), Option<Vec<u8>>>,
    seen_time: Option<Vec<u8>>,
}

impl Projection {
    /// `value`, the projection of `state` (checked whole, as [`project`] and a redaction scrub leave it), by rows;
    /// observed as it stands.
    pub fn new(header: &Header, state: &State, value: Value) -> R<Projection> {
        let mut p = Projection {
            next: 0,
            rows: KEYED.map(|k| (k, Keyed::new())).into(),
            time: Vec::new(),
            defined: BTreeSet::new(),
            seen_next: 0,
            seen_rows: BTreeMap::new(),
            seen_time: None,
        };
        let rows = p.whole(header, state, value)?;
        p.commit(rows);
        p.observed();
        Ok(p)
    }

    /// The rows of `value`, the projection of `state` checked whole, that differ from these.
    pub fn whole(&self, header: &Header, state: &State, value: Value) -> R<Rows> {
        let Value::Map(mut m) = value else {
            return bad("expected a map");
        };
        let next = uint(field(&m, 1)?)?;
        let mut rows = Vec::new();
        for k in KEYED {
            let Some(Value::Array(list)) = m.remove(&k) else {
                return bad("expected an array");
            };
            let kept = &self.rows[&k];
            let mut ids = BTreeSet::new();
            for row in list {
                let id = match &row {
                    Value::Array(p) if p.len() == 2 => read_id(&p[0])?,
                    _ => return bad("expected an id/value pair"),
                };
                ids.insert(id);
                let b = row_bytes(row)?;
                if kept.get(&id) != Some(&b) {
                    rows.push((k, id, Some(b)));
                }
            }
            rows.extend(
                kept.keys()
                    .filter(|i| !ids.contains(i))
                    .map(|i| (k, *i, None)),
            );
        }
        let time = time_bytes(m.remove(&7).ok_or_else(|| Refusal {
            name: "public-stream-record",
            detail: "missing field 7".into(),
        })?)?;
        Ok(Rows {
            rows,
            time: Some(time),
            next,
            defined: Some(defined_kinds(header.zone, state.nodes.values())),
        })
    }

    /// The rows `t`, what one effect changed, may have changed in the projection of `state` (the state after it), each
    /// worked out and checked as [`project`] and [`validate_projection`] would; `None` where that cannot be told row by
    /// row (a kind's definition, a node made where something already names it, a row that does not check): the
    /// caller then projects the world whole, which refuses as it always did.
    pub fn rows(
        &self,
        header: &Header,
        state: &State,
        redactions: &crate::views::Redactions,
        t: &Touched,
    ) -> Option<Rows> {
        let mut rows = Vec::new();
        if !t.made.is_empty() {
            // Nothing may name a node made here yet: no node but one made with it under it, no flight holding it, no
            // timer on it, and, for one not public (it hides a link's end), no link at it but one set here.
            let named = |id: &Id| t.made.contains(id);
            if state
                .nodes
                .iter()
                .any(|(i, n)| n.parent.is_some_and(|p| named(&p)) && !named(i))
                || state.in_flight.values().any(|f| {
                    f.nodes
                        .iter()
                        .any(|(i, n)| named(i) || n.parent.is_some_and(|p| named(&p)))
                })
                || state.timers.values().any(|tm| named(&tm.node))
            {
                return None;
            }
            let hidden =
                |id: &Id| named(id) && state.nodes.get(id).is_some_and(|n| !public(n.audience));
            if state
                .links
                .iter()
                .any(|(i, l)| !t.links.contains(i) && l.ends.iter().any(hidden))
                || state
                    .in_flight
                    .values()
                    .any(|f| f.links.values().any(|l| l.ends.iter().any(hidden)))
            {
                return None;
            }
        }
        // A flight the effect starts, with the nodes and links it holds after it (#8908).
        let mut aloft = (BTreeSet::new(), BTreeSet::new());
        for f in t.flights.iter().filter_map(|id| state.in_flight.get(id)) {
            aloft
                .0
                .extend(f.nodes.keys().filter(|i| !t.nodes.contains(i)));
            aloft
                .1
                .extend(f.links.keys().filter(|i| !t.links.contains(i)));
        }
        // The one flight holding `id` among its nodes (or its links), if any; `None` when more than one, or a node is
        // also live, which a projection refuses or keeps only one of.
        let holding = |id: &Id, node: bool| -> Option<Option<&Flight>> {
            let mut fs = state.in_flight.values().filter(|f| {
                if node {
                    f.nodes.contains_key(id)
                } else {
                    f.links.contains_key(id)
                }
            });
            let f = fs.next();
            (fs.next().is_none() && !(node && f.is_some() && state.nodes.contains_key(id)))
                .then_some(f)
        };
        for id in t.nodes.iter().chain(&aloft.0) {
            let n = match state.nodes.get(id) {
                Some(n) => Some(n),
                None if t.aloft => None,
                None => return None,
            };
            if let Some(n) = n
                && crate::kinds::defined::is_definition(n.kind.as_str())
            {
                return None;
            }
            let row = match n {
                Some(n) if public(n.audience) => {
                    if (t.aloft || t.made.contains(id)) && !chain_ends(state, n.parent) {
                        return None;
                    }
                    validate_node(header, &self.defined, *id, n).ok()?;
                    let v = crate::audience::scrub(n.to_value(), redactions);
                    validate_node(header, &self.defined, *id, &NodeState::read(&v).ok()?).ok()?;
                    Some(row_bytes(pair(*id, v)).ok()?)
                }
                _ => None,
            };
            rows.push((2, *id, row));
            if !t.aloft {
                continue;
            }
            // Among the opaque flying nodes (field 8): a public one of a flight whose root is not.
            let row = match holding(id, true)? {
                Some(f) => {
                    let n = &f.nodes[id];
                    if crate::kinds::defined::is_definition(n.kind.as_str()) {
                        return None;
                    }
                    if flight_node_shown(n) && !chain_ends(state, n.parent) {
                        return None;
                    }
                    if !f.nodes.get(&f.root).is_some_and(flight_node_shown) && flight_node_shown(n)
                    {
                        validate_node(header, &self.defined, *id, n).ok()?;
                        let v = crate::audience::scrub(n.to_value(), redactions);
                        let read = NodeState::read(&v).ok()?;
                        validate_node(header, &self.defined, *id, &read).ok()?;
                        Some(row_bytes(pair(*id, v)).ok()?)
                    } else {
                        None
                    }
                }
                None => None,
            };
            rows.push((8, *id, row));
        }
        for id in t.links.iter().chain(&aloft.1) {
            let row = match state.links.get(id) {
                Some(l)
                    if public(l.audience)
                        && l.ends
                            .iter()
                            .all(|i| audience_of(state, *i).is_none_or(public)) =>
                {
                    let owner = l.ends[usize::from(l.owner == End::Second)];
                    if !state.nodes.get(&owner).is_some_and(|n| public(n.audience)) {
                        return None;
                    }
                    let v = crate::audience::scrub(l.to_value(), redactions);
                    let r = LinkState::read(&v).ok()?;
                    if !public(r.audience) || r.ends[usize::from(r.owner == End::Second)] != owner {
                        return None;
                    }
                    Some(row_bytes(pair(*id, v)).ok()?)
                }
                _ => None,
            };
            rows.push((3, *id, row));
            if !t.aloft {
                continue;
            }
            // Among the opaque flying links (field 9): one a flight whose root is not public shows.
            let audience = |i: &Id| audience_of(state, *i);
            let row = match holding(id, false)? {
                Some(f)
                    if !f.nodes.get(&f.root).is_some_and(flight_node_shown)
                        && flight_link_shown(f, &f.links[id], &audience) =>
                {
                    let l = &f.links[id];
                    let owner = l.ends[usize::from(l.owner == End::Second)];
                    let v = crate::audience::scrub(l.to_value(), redactions);
                    let r = LinkState::read(&v).ok()?;
                    if !public(r.audience) || r.ends[usize::from(r.owner == End::Second)] != owner {
                        return None;
                    }
                    Some(row_bytes(pair(*id, v)).ok()?)
                }
                _ => None,
            };
            rows.push((9, *id, row));
        }
        // A flight whose root is public, whole (field 4).
        for id in &t.flights {
            let row = match state.in_flight.get(id) {
                Some(f) => {
                    let audience = |i: &Id| audience_of(state, *i);
                    match flight_shown(f, f.to_value(), &audience).ok()? {
                        Shown::Flight(v) => {
                            validate_flight(header, &self.defined, &v, &mut |_, _| Ok(())).ok()?;
                            let v = crate::audience::scrub(v, redactions);
                            validate_flight(header, &self.defined, &v, &mut |_, _| Ok(())).ok()?;
                            Some(row_bytes(pair(*id, v)).ok()?)
                        }
                        Shown::Opaque(..) => None,
                    }
                }
                None => None,
            };
            rows.push((4, *id, row));
        }
        for id in &t.timers {
            let row = match state.timers.get(id) {
                Some(tm) if seen(state, tm.node) => {
                    let v = crate::audience::scrub(tm.to_value(), redactions);
                    let m = map(&v).ok()?;
                    if m.len() != 3
                        || !read_id(m.get(&1)?).is_ok_and(|o| seen(state, o))
                        || super::read_int(m.get(&2), "timer due").is_err()
                        || !matches!(m.get(&3), Some(Value::Text(_)))
                    {
                        return None;
                    }
                    Some(row_bytes(pair(*id, v)).ok()?)
                }
                _ => None,
            };
            rows.push((6, *id, row));
        }
        let time = if t.time {
            let v = crate::audience::scrub(
                Value::Array(state.time.iter().map(|e| e.to_value()).collect()),
                redactions,
            );
            validate_times(&v).ok()?;
            Some(time_bytes(v).ok()?)
        } else {
            None
        };
        Some(Rows {
            rows,
            time,
            next: state.next,
            defined: None,
        })
    }

    /// Whether `r` changes anything but field 1: what makes an effect observed.
    pub fn changes(&self, r: &Rows) -> bool {
        r.rows
            .iter()
            .any(|(k, id, b)| self.rows[k].get(id) != b.as_ref())
            || r.time.as_ref().is_some_and(|t| *t != self.time)
    }

    /// Takes `r` in, keeping each row it changes as it was at the last observation.
    pub fn commit(&mut self, r: Rows) {
        for (k, id, b) in r.rows {
            let rows = self.rows.get_mut(&k).expect("a keyed field");
            if rows.get(&id) == b.as_ref() {
                continue;
            }
            let was = match b {
                Some(b) => rows.insert(id, b),
                None => rows.remove(&id),
            };
            self.seen_rows.entry((k, id)).or_insert(was);
        }
        if let Some(t) = r.time
            && t != self.time
        {
            let was = std::mem::replace(&mut self.time, t);
            self.seen_time.get_or_insert(was);
        }
        self.next = r.next;
        if let Some(d) = r.defined {
            self.defined = d;
        }
    }

    /// The projection as it stands is the one observed.
    pub fn observed(&mut self) {
        self.seen_rows.clear();
        self.seen_time = None;
        self.seen_next = self.next;
    }

    /// [`observation_delta`] from the projection last observed to this one, read from the rows changed since, which
    /// it then observes. A node's row larger than [`WHOLE_MOST`] that changed only in some rows of one field is told as
    /// those rows ([`FIELD_ROWS`]): a creator digs one tile, and the megabytes of ground round it aren't told again.
    pub fn observe(&mut self) -> R<Value> {
        let mut delta = BTreeMap::new();
        if self.next != self.seen_next {
            delta.insert(1, Value::Uint(self.next));
        }
        let mut alone = Vec::new();
        for ((k, id), was) in std::mem::take(&mut self.seen_rows) {
            let now = self.rows[&k].get(&id);
            if now == was.as_ref() {
                continue;
            }
            let row = match now {
                Some(b) => decoded(b)?,
                None => Value::Array(vec![id.to_value()]),
            };
            if let Some(was) = was.filter(|w| k == 2 && now.is_some() && w.len() > WHOLE_MOST)
                && let Some(rows) = field_rows(&[decoded(&was)?], &row, false)?
            {
                alone.push(rows);
                continue;
            }
            match delta.entry(k).or_insert_with(|| Value::Array(Vec::new())) {
                Value::Array(rows) => rows.push(row),
                _ => unreachable!("a keyed field's rows"),
            }
        }
        if !alone.is_empty() {
            delta.insert(FIELD_ROWS, Value::Array(alone));
        }
        if self.seen_time.take().is_some_and(|t| t != self.time) {
            delta.insert(7, decoded(&self.time)?);
        }
        self.seen_next = self.next;
        Ok(Value::Map(delta))
    }

    /// [`digest`] of the projection (#8923): only the buckets changed since it was last worked out are hashed again.
    pub fn digest(&self) -> Vec<u8> {
        digest_top(
            &crate::encode::head(0, self.next),
            &self.time,
            KEYED.iter().map(|k| self.rows[k].hash()),
        )
    }

    /// The projection whole, read back from its rows.
    pub fn value(&self) -> R<Value> {
        let mut m = BTreeMap::from([(1, Value::Uint(self.next)), (7, decoded(&self.time)?)]);
        for (k, rows) in &self.rows {
            m.insert(
                *k,
                Value::Array(
                    rows.in_order()
                        .into_iter()
                        .map(|(_, b)| decoded(b))
                        .collect::<R<_>>()?,
                ),
            );
        }
        Ok(Value::Map(m))
    }
}

/// A keyed field's rows as a [`Projection`] keeps them (#8923): each row's encoding by id, in its [`bucket`], with
/// each bucket's hash and the field's once worked out, forgotten when a row in it changes.
struct Keyed {
    buckets: Vec<BTreeMap<Id, Vec<u8>>>,
    hashes: std::cell::RefCell<Vec<Option<[u8; 32]>>>,
    field: std::cell::Cell<Option<[u8; 32]>>,
}

impl Keyed {
    fn new() -> Keyed {
        Keyed {
            buckets: (0..BUCKETS).map(|_| BTreeMap::new()).collect(),
            hashes: std::cell::RefCell::new(vec![Some(EMPTY); BUCKETS]),
            field: std::cell::Cell::new(None),
        }
    }
    fn get(&self, id: &Id) -> Option<&Vec<u8>> {
        self.buckets[bucket(*id)].get(id)
    }
    fn insert(&mut self, id: Id, b: Vec<u8>) -> Option<Vec<u8>> {
        let i = bucket(id);
        self.forget(i);
        self.buckets[i].insert(id, b)
    }
    fn remove(&mut self, id: &Id) -> Option<Vec<u8>> {
        let i = bucket(*id);
        self.forget(i);
        self.buckets[i].remove(id)
    }
    fn forget(&mut self, i: usize) {
        #[cfg(test)]
        if stale::on() {
            return;
        }
        self.hashes.get_mut()[i] = None;
        self.field.set(None);
    }
    fn keys(&self) -> impl Iterator<Item = &Id> {
        self.buckets.iter().flat_map(|b| b.keys())
    }
    /// Every row, in id order.
    fn in_order(&self) -> Vec<(&Id, &Vec<u8>)> {
        let mut all: Vec<_> = self.buckets.iter().flat_map(|b| b.iter()).collect();
        all.sort_unstable_by_key(|(id, _)| **id);
        all
    }
    /// The field's hash, worked out again where a row in it changed.
    fn hash(&self) -> [u8; 32] {
        if let Some(h) = self.field.get() {
            return h;
        }
        let h = field_hash(self.hashes().into_iter());
        self.field.set(Some(h));
        h
    }
    /// Each bucket's hash, worked out again where a row in it changed.
    fn hashes(&self) -> Vec<[u8; 32]> {
        let mut hashes = self.hashes.borrow_mut();
        for (i, h) in hashes.iter_mut().enumerate() {
            if h.is_none() {
                let rows = &self.buckets[i];
                *h = Some(if rows.is_empty() {
                    EMPTY
                } else {
                    let mut s = Sha256::new();
                    for b in rows.values() {
                        s.update(b);
                    }
                    s.finish()
                });
            }
        }
        hashes.iter().map(|h| h.expect("worked out")).collect()
    }
}

/// Test only: a [`Keyed`] never forgets a bucket's hash, so the property test is shown to catch a stale one.
#[cfg(test)]
#[path = "public/stale_tests.rs"]
mod stale;

pub fn context(
    baseline: &[u8],
    before: &Value,
    after: &Value,
    record: u64,
    duplicates: &[(u64, Id)],
    changed: &[(Id, u64)],
) -> R<Vec<u8>> {
    let format = baseline_format(baseline);
    context_with(
        baseline,
        &digest_in(format, before)?,
        &digest_in(format, after)?,
        context_delta(before, after)?,
        record,
        duplicates,
        changed,
    )
}

/// The delta [`context`] carries from `before` to `after`: per-id rows for the keyed fields, whole values for the
/// rest. A writer that already holds both digests passes it to [`context_with`] and gets [`context`]'s bytes without
/// hashing either state again (#4192).
pub fn context_delta(before: &Value, after: &Value) -> R<Value> {
    let old = map(before)?;
    let new = map(after)?;
    let mut delta = BTreeMap::new();
    for (k, v) in new.iter().filter(|(k, v)| old.get(k) != Some(v)) {
        if [2, 3, 4, 6, 8, 9].contains(k) {
            let a = pairs(&old[k])?;
            let b = pairs(v)?;
            let ids: BTreeSet<Id> = a.keys().chain(b.keys()).copied().collect();
            let rows = ids
                .into_iter()
                .filter(|i| a.get(i) != b.get(i))
                .map(|i| {
                    let mut row = vec![i.to_value()];
                    row.extend(b.get(&i).cloned());
                    Value::Array(row)
                })
                .collect();
            delta.insert(*k, Value::Array(rows));
        } else {
            delta.insert(*k, v.clone());
        }
    }
    Ok(Value::Map(delta))
}

/// [`context`] from the digests of the states before and after and the delta between them, already worked out (#3799):
/// the same bytes. In a generation whose baseline is [`FORMAT`] or [`PACKED_FORMAT`] the context travels packed, `{1: 2, 2: lz-packed plain
/// context}` (it was some 60% of a busy world's part bytes, its node rows and ids repeating part after part); in any
/// other (a [`PLAIN_FORMAT`] one) it stays plain, so a page that reads only that format plays it to its end.
pub fn context_with(
    baseline: &[u8],
    before: &[u8],
    after: &[u8],
    delta: Value,
    record: u64,
    duplicates: &[(u64, Id)],
    changed: &[(Id, u64)],
) -> R<Vec<u8>> {
    context_of(
        &sha256(baseline),
        baseline_format(baseline),
        before,
        after,
        delta,
        record,
        duplicates,
        changed,
    )
}

/// [`context_with`] for a writer that keeps only its baseline's SHA-256 and [`baseline_format`], not its bytes
/// (#6012): the same bytes.
#[allow(clippy::too_many_arguments)]
pub fn context_of(
    baseline_hash: &[u8],
    format: Option<u64>,
    before: &[u8],
    after: &[u8],
    delta: Value,
    record: u64,
    duplicates: &[(u64, Id)],
    changed: &[(Id, u64)],
) -> R<Vec<u8>> {
    let plain = plain_context(
        baseline_hash,
        before,
        after,
        delta,
        record,
        duplicates,
        changed,
    )?;
    // Packed from PACKED_FORMAT on; any other keeps the form every reader reads.
    if !bucketed(format) && format != Some(PACKED_FORMAT) {
        return Ok(plain);
    }
    encoded(&Value::Map(BTreeMap::from([
        (1, Value::Uint(PACKED)),
        (2, Value::Bytes(super::lz::pack(&plain))),
    ])))
}

/// The context's record, as a plain map's bytes.
fn plain_context(
    baseline_hash: &[u8],
    before: &[u8],
    after: &[u8],
    delta: Value,
    record: u64,
    duplicates: &[(u64, Id)],
    changed: &[(Id, u64)],
) -> R<Vec<u8>> {
    encoded(&Value::Map(BTreeMap::from([
        (1, Value::Uint(CONTEXT)),
        (2, Value::Bytes(baseline_hash.to_vec())),
        (3, Value::Bytes(before.to_vec())),
        (4, Value::Bytes(after.to_vec())),
        (5, delta),
        (6, Value::Uint(record)),
        (
            7,
            Value::Array(
                duplicates
                    .iter()
                    .map(|(s, i)| Value::Array(vec![Value::Uint(*s), i.to_value()]))
                    .collect(),
            ),
        ),
        (
            8,
            Value::Array(
                changed
                    .iter()
                    .map(|(i, v)| Value::Array(vec![i.to_value(), Value::Uint(*v)]))
                    .collect(),
            ),
        ),
    ])))
}

/// A delta's key for node rows changed only in some rows of one field (#8380): `[[id, field, [row, ...]], ...]`, each
/// the node's row as it was with those rows in place in that field ([`crate::edit::replaced_rows`]). A land edit then
/// carries the terrain tiles it changes, never the ground's whole row again. A reader puts each back as a key-2 row of
/// the node's whole row ([`expanded`]) before anything else reads the delta, so every path plays what it always did.
pub const FIELD_ROWS: u64 = 10;

/// The largest row of a node that a history's observation always tells whole ([`Projection::observe`]). A saved minute
/// keeps every observation in it, so a larger one told whole at each small change was more than a minute may hold.
const WHOLE_MOST: usize = 64 << 10;

/// The node's fields in a projection row's value (`NodeState::to_value`, key 5).
const NODE_FIELDS: u64 = 5;

/// `delta` with each key-2 row whose node's row in `before` differs from it only in some rows of one field moved to
/// [`FIELD_ROWS`] as those rows (#8380), where they come to less than half the field's bytes. Any other row stays.
pub fn compacted(before: &Value, delta: Value) -> R<Value> {
    let Value::Map(mut d) = delta else {
        return bad("expected a map");
    };
    let Some(Value::Array(rows)) = d.remove(&2) else {
        return Ok(Value::Map(d));
    };
    let old = arr(field(map(before)?, 2)?)?;
    let mut kept = Vec::with_capacity(rows.len());
    let mut moved = Vec::new();
    for row in rows {
        match field_rows(old, &row, crate::edit::cells::writing())? {
            Some(f) => moved.push(f),
            None => kept.push(row),
        }
    }
    d.insert(2, Value::Array(kept));
    if !moved.is_empty() {
        d.insert(FIELD_ROWS, Value::Array(moved));
    }
    Ok(Value::Map(d))
}

/// `[id, field, rows]` for `row`, a delta's `[id, value]`, when the node's row in `old` differs from `value` only in
/// some rows of one field, and those rows are under half the field's bytes. `cells`: a row may go as its cells row.
fn field_rows(old: &[Value], row: &Value, cells: bool) -> R<Option<Value>> {
    let [id, new] = arr(row)? else {
        return Ok(None);
    };
    let Some(i) = row_index(old, read_id(id)?)? else {
        return Ok(None);
    };
    let (_, was) = id_value(&old[i])?;
    let (Value::Map(a), Value::Map(b)) = (was, new) else {
        return Ok(None);
    };
    if a.len() != b.len()
        || a.iter()
            .any(|(k, v)| *k != NODE_FIELDS && b.get(k) != Some(v))
    {
        return Ok(None);
    }
    let (Some(Value::Map(fa)), Some(Value::Map(fb))) = (a.get(&NODE_FIELDS), b.get(&NODE_FIELDS))
    else {
        return Ok(None);
    };
    if fa.len() != fb.len() || fa.keys().ne(fb.keys()) {
        return Ok(None);
    }
    let mut differ = fa.iter().filter(|(k, v)| fb.get(k) != Some(v));
    let (Some((f, va)), None) = (differ.next(), differ.next()) else {
        return Ok(None);
    };
    let vb = &fb[f];
    let Some(rows) = crate::edit::changed_rows_as(va, vb, cells) else {
        return Ok(None);
    };
    let rows = Value::Array(rows);
    if encoded(&rows)?.len() * 2 >= encoded(vb)?.len() {
        return Ok(None);
    }
    Ok(Some(Value::Array(vec![id.clone(), Value::Uint(*f), rows])))
}

/// `delta` with its [`FIELD_ROWS`] put back as key-2 rows, each the node's row in `state` with its rows in place, in
/// id order with the rest; a delta without them as it is.
pub fn expanded(state: &Value, delta: &Value) -> R<Value> {
    let d = map(delta)?;
    let Some(moved) = d.get(&FIELD_ROWS) else {
        return Ok(delta.clone());
    };
    let old = arr(field(map(state)?, 2)?)?;
    let mut rows: BTreeMap<Id, Value> = BTreeMap::new();
    let mut order = Vec::new();
    if let Some(v) = d.get(&2) {
        for row in arr(v)? {
            let id = read_id(arr(row)?.first().ok_or_else(|| Refusal {
                name: "public-stream-record",
                detail: "delta row shape".into(),
            })?)?;
            if rows.insert(id, row.clone()).is_some() {
                return bad("duplicate delta id");
            }
            order.push(id);
        }
    }
    for m in arr(moved)? {
        let [id, f, these] = arr(m)? else {
            return bad("field rows shape");
        };
        let id = read_id(id)?;
        let f = uint(f)?;
        let Some(i) = row_index(old, id)? else {
            return bad("field rows of a node not in the state");
        };
        let (_, was) = id_value(&old[i])?;
        let mut node = map(was)?.clone();
        let Some(Value::Map(fields)) = node.get_mut(&NODE_FIELDS) else {
            return bad("a node row without fields");
        };
        let Some(to) = crate::edit::replaced_rows(fields.get(&f), arr(these)?) else {
            return bad("field rows that replace no rows");
        };
        fields.insert(f, to);
        if rows
            .insert(id, Value::Array(vec![id.to_value(), Value::Map(node)]))
            .is_some()
        {
            return bad("duplicate delta id");
        }
    }
    let mut out = d.clone();
    out.remove(&FIELD_ROWS);
    out.insert(2, Value::Array(rows.into_values().collect()));
    Ok(Value::Map(out))
}

/// The index of `id`'s row in `rows`, a projection key's `[[id, value], ...]` in id order (#3799).
fn row_index(rows: &[Value], id: Id) -> R<Option<usize>> {
    Ok(row_position(rows, id)?.ok())
}

/// `Ok(index)` of `id`'s row in `rows`, or `Err(index)`: where a row for it would go (a node a cut makes).
fn row_position(rows: &[Value], id: Id) -> R<Result<usize, usize>> {
    let (mut lo, mut hi) = (0, rows.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let row = arr(&rows[mid])?;
        let Some(r) = row.first() else {
            return bad("expected an id/value pair");
        };
        match read_id(r)?.cmp(&id) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => return Ok(Ok(mid)),
        }
    }
    Ok(Err(lo))
}

/// What a delta played in place swaps into the state (#3799): the version, node rows by index, the rows of the nodes
/// it makes, and the timers and links whole. Swapped in, it holds what it replaced, so swapping it in again puts the
/// state back.
struct Plan {
    v1: Value,
    rows: Vec<(usize, Value)>,
    /// The rows of the nodes the delta makes, each with the index of the old row it goes before, in id order.
    added: Vec<(usize, Value)>,
    /// Whether the rows made are in the state now (and the rows of the nodes gone out of it).
    added_in: bool,
    /// The nodes the delta takes out (a Soul's body retired, a thing removed), each with its old row's index and,
    /// while the plan is in the state, that row; in index order.
    removed: Vec<(usize, Id, Value)>,
    timers: Option<Value>,
    links: Option<Value>,
    /// The nodes whose frame the delta changes or makes, each with its new parent (#4192).
    moved: Vec<(Id, Option<Id>)>,
}

impl Plan {
    /// Where old row `i` is once the rows made are in the state and the rows gone are out of it.
    fn index_after(&self, i: usize) -> usize {
        i + self.added.iter().filter(|(at, _)| *at <= i).count()
            - self.removed.iter().filter(|(at, ..)| *at < i).count()
    }
    /// Where the `k`th row made is once the rows made are in the state and the rows gone are out of it: before old
    /// row `at`, after the rows made before it, less the rows gone before `at`.
    fn made_at(&self, k: usize) -> usize {
        let at = self.added[k].0;
        at + k - self.removed.iter().filter(|(r, ..)| *r < at).count()
    }
    /// `enc`, the encodings of the node rows before the plan, made those of `state`, which holds the plan: the swapped
    /// rows' new encodings, the rows gone taken out, then the rows made (T-late) put in where they are, the first
    /// first. Each encoding is worked out before `enc` changes.
    fn encodings_after(&self, enc: &mut Vec<Vec<u8>>, state: &Value) -> R<()> {
        let rows = arr(field(map(state)?, 2)?)?;
        let new: Vec<(usize, Vec<u8>)> = self
            .rows
            .iter()
            .map(|(i, _)| Ok((*i, encoded(&rows[self.index_after(*i)])?)))
            .collect::<R<_>>()?;
        let made: Vec<(usize, Vec<u8>)> = (0..self.added.len())
            .map(|k| Ok((self.made_at(k), encoded(&self.added[k].1)?)))
            .collect::<R<_>>()?;
        for (i, e) in new {
            enc[i] = e;
        }
        for (at, ..) in self.removed.iter().rev() {
            enc.remove(*at);
        }
        for (at, e) in made {
            enc.insert(at, e);
        }
        Ok(())
    }
    fn swap(&mut self, state: &mut Value) {
        let Value::Map(m) = state else {
            unreachable!("validated state")
        };
        if let Some(v) = m.get_mut(&1) {
            std::mem::swap(v, &mut self.v1);
        }
        if let Some(Value::Array(nodes)) = m.get_mut(&2) {
            // The rows replaced at their old indices: the rows made are taken out first, and put in after, so that
            // each old index holds. Put in, the rows gone go first, the last first, then the rows made, the first
            // first, each where it ends ([`Plan::made_at`]); taken out, the other way round.
            if self.added_in {
                for k in (0..self.added.len()).rev() {
                    nodes.remove(self.made_at(k));
                }
                // The rows gone back at their old indices, the first first, so that each old index holds.
                for (at, _, row) in &mut self.removed {
                    nodes.insert(*at, std::mem::replace(row, Value::Array(Vec::new())));
                }
            }
            for (i, row) in &mut self.rows {
                std::mem::swap(&mut nodes[*i], row);
            }
            if !self.added_in {
                for (at, _, row) in self.removed.iter_mut().rev() {
                    *row = nodes.remove(*at);
                }
                for k in 0..self.added.len() {
                    nodes.insert(self.made_at(k), self.added[k].1.clone());
                }
            }
            self.added_in = !self.added_in;
        }
        if let (Some(t), Some(v)) = (self.timers.as_mut(), m.get_mut(&6)) {
            std::mem::swap(v, t);
        }
        if let (Some(l), Some(v)) = (self.links.as_mut(), m.get_mut(&3)) {
            std::mem::swap(v, l);
        }
    }
}

/// Every node `validate` walks the frames of (live, opaque and in public flights), each with its parent, and the
/// children of each (#4192): what a delta that moves nodes to new frames is checked against without the whole state.
/// With them, the kinds the state's definitions name ([`defined_kinds`], #4954): a delta played in place never makes,
/// changes or takes out a definition, so they hold while the frames are kept.
#[derive(Default)]
struct Frames {
    parent: BTreeMap<Id, Option<Id>>,
    children: BTreeMap<Id, BTreeSet<Id>>,
    defined: BTreeSet<String>,
}

impl Frames {
    fn of(state: &Value, zone: Id) -> R<Frames> {
        let m = map(state)?;
        let mut f = Frames::default();
        // The root's live children that are definitions, read whole: few, as `validate` reads them.
        let mut live = Vec::new();
        for row in arr(field(m, 2)?)? {
            let r = arr(row)?;
            if r.len() == 2 && map(&r[1])?.get(&2).map(read_id).transpose()? == Some(zone) {
                let n = NodeState::read(&r[1])?;
                if crate::kinds::defined::is_definition(n.kind.as_str()) {
                    live.push(n);
                }
            }
        }
        f.defined = defined_kinds(zone, live.iter());
        let mut add = |rows: &Value| -> R<()> {
            for row in arr(rows)? {
                let r = arr(row)?;
                if r.len() != 2 {
                    return bad("expected an id/value pair");
                }
                let parent = match map(&r[1])?.get(&2) {
                    Some(p) => Some(read_id(p)?),
                    None => None,
                };
                let id = read_id(&r[0])?;
                f.parent.insert(id, parent);
                if let Some(p) = parent {
                    f.children.entry(p).or_default().insert(id);
                }
            }
            Ok(())
        };
        add(field(m, 2)?)?;
        add(field(m, 8)?)?;
        for row in arr(field(m, 4)?)? {
            add(field(map(&arr(row)?[1])?, 5)?)?;
        }
        Ok(f)
    }
    fn reparent(&mut self, id: Id, to: Option<Id>) {
        if let Some(Some(old)) = self.parent.insert(id, to)
            && let Some(c) = self.children.get_mut(&old)
        {
            c.remove(&id);
        }
        if let Some(p) = to {
            self.children.entry(p).or_default().insert(id);
        }
    }
    /// A node gone out of the state (`in_place` takes one out only with every node under it).
    fn remove(&mut self, id: Id) {
        if let Some(Some(old)) = self.parent.remove(&id)
            && let Some(c) = self.children.get_mut(&old)
        {
            c.remove(&id);
        }
        self.children.remove(&id);
    }
    /// Whether `validate`'s frame walk passes for every node whose frame chain the moves change: the moved nodes and
    /// everything under them. Any other node's chain is as it was, already valid.
    fn allow(&self, moved: &BTreeMap<Id, Option<Id>>) -> bool {
        let up = |id: &Id| -> Option<Id> {
            match moved.get(id) {
                Some(p) => *p,
                None => self.parent.get(id).copied().flatten(),
            }
        };
        let mut todo: Vec<Id> = moved.keys().copied().collect();
        let mut seen = BTreeSet::new();
        while let Some(n) = todo.pop() {
            if !seen.insert(n) {
                continue;
            }
            // `validate`'s walk, on the moved frames.
            let mut parent = up(&n);
            let mut visited = BTreeSet::new();
            for _ in 0..=DEPTH_LIMIT {
                let Some(id) = parent else { break };
                if !visited.insert(id) {
                    return false;
                }
                // A node the delta makes is walked on too: it is in `moved`, not yet in `parent`.
                parent = if self.parent.contains_key(&id) || moved.contains_key(&id) {
                    up(&id)
                } else {
                    None
                };
                if parent.is_none() {
                    break;
                }
            }
            if parent.is_some() {
                return false;
            }
            todo.extend(
                self.children
                    .get(&n)
                    .into_iter()
                    .flatten()
                    .filter(|c| !moved.contains_key(c)),
            );
        }
        true
    }
}

/// Whether `delta` can be played in place on `state` (#3799, #4192): it holds the version (key 1), rows of key 2, each
/// replacing a live node's row, each node valid alone, and a frame changed only where the frame walk of `validate`
/// still passes for the node and everything under it; rows of key 3, links added, changed or removed, each added one
/// public and owned by a live node; and rows of key 6, timers set, changed or cleared, each owned by a node of the
/// state. A row of a node not in the state is a node made (T-late): checked as `validate` checks a node, its id in no
/// other row, its frame walked as a moved node's. A row of key 2 with no value is a live node gone (a Soul's body
/// retired, a thing removed, an activity ended): one that is not a definition or the root, that owns no link and no
/// timer left, and that no node but one gone with it, opaque or flying, has as its frame (a node taken out with what
/// is under it, the stream producer's cut of a remove). Nodes gone and nodes made can be in one delta (a crowd's
/// activities ending and starting in one cut). Every node row's kind is pinned by
/// the header or by a definition in the state (#4954: the group gestures a release adds are pinned so).
/// No flight changes, so the whole-state checks read nothing that changes but these rows. Its plan; none when the delta
/// is any other, or when it is unsure: the whole path then decides. (Before a node gone was played in place, every part
/// that took one out cloned and checked the whole state: about 100 ms a part on Eden's 10,000 nodes, so a viewer
/// joining late in a generation of such parts waited seconds for its first frame.)
fn in_place(
    header: &Header,
    state: &Value,
    delta: &BTreeMap<u64, Value>,
    frames: &std::cell::RefCell<Option<Frames>>,
) -> R<Option<Plan>> {
    if delta.keys().any(|k| ![1, 2, 3, 6].contains(k)) {
        return Ok(None);
    }
    let Some(v1) = delta.get(&1) else {
        return Ok(None);
    };
    uint(v1)?;
    let m = map(state)?;
    let rows = arr(field(m, 2)?)?;
    let mut out = Vec::new();
    let mut added: Vec<(usize, Id, Value)> = Vec::new();
    let mut ids = BTreeSet::new();
    let mut moved = BTreeMap::new();
    let mut removed: Vec<(usize, Id, Value)> = Vec::new();
    // The kinds the state's definitions name (#4954: a Soul Action the release added is one), from the frames' cache,
    // read only when a row's kind is one the header does not pin: a row of such a kind plays in place as any other.
    let mut defined: Option<BTreeSet<String>> = None;
    let mut kinds = |kind: &Name| -> R<BTreeSet<String>> {
        if pinned(header, &BTreeSet::new(), kind) {
            return Ok(BTreeSet::new());
        }
        if defined.is_none() {
            let mut f = frames.borrow_mut();
            if f.is_none() {
                *f = Some(Frames::of(state, header.zone)?);
            }
            defined = f.as_ref().map(|f| f.defined.clone());
        }
        Ok(defined.clone().unwrap_or_default())
    };
    for row in delta.get(&2).map(arr).transpose()?.unwrap_or(&[]) {
        let r = arr(row)?;
        if !(1..=2).contains(&r.len()) {
            return Ok(None);
        }
        let id = read_id(&r[0])?;
        if !ids.insert(id) {
            return Ok(None);
        }
        if r.len() == 1 {
            // A node gone: a live one, not the root, a definition or of a kind the header does not pin.
            let Ok(i) = row_position(rows, id)? else {
                return Ok(None);
            };
            let old = NodeState::read(&arr(&rows[i])?[1])?;
            if id == header.zone
                || !pinned(header, &kinds(&old.kind)?, &old.kind)
                || crate::kinds::defined::is_definition(old.kind.as_str())
            {
                return Ok(None);
            }
            // The swap and the encodings' update take the rows gone in index order: any other is left to the whole path.
            if removed.last().is_some_and(|(last, ..)| *last >= i) {
                return Ok(None);
            }
            removed.push((i, id, Value::Array(Vec::new())));
            continue;
        }
        let i = match row_position(rows, id)? {
            Ok(i) => i,
            // A node the cut makes (T-late): a live row of its own, its id in no other row of the state (opaque or in
            // a public flight), valid alone and pinned, and its frame walked like a moved node's. In id order, after
            // any made before it.
            Err(at) => {
                let new = NodeState::read(&r[1])?;
                let defined = kinds(&new.kind)?;
                if id == header.zone
                    || !pinned(header, &defined, &new.kind)
                    || crate::kinds::defined::is_definition(new.kind.as_str())
                    || added.last().is_some_and(|(_, last, _)| *last >= id)
                    || row_index(arr(field(m, 8)?)?, id)?.is_some()
                    || pairs(field(m, 4)?)?.values().any(|f| {
                        map(f)
                            .and_then(|f| pairs(field(f, 5)?))
                            .map_or(true, |n| n.contains_key(&id))
                    })
                {
                    return Ok(None);
                }
                validate_node(header, &defined, id, &new)?;
                moved.insert(id, new.parent);
                added.push((at, id, Value::Array(vec![id.to_value(), r[1].clone()])));
                continue;
            }
        };
        let (old, new) = (
            NodeState::read(&arr(&rows[i])?[1])?,
            NodeState::read(&r[1])?,
        );
        // A kind neither the header nor a definition in the state pins, or a definition, is checked against the whole
        // state (#3697).
        let defined = kinds(&new.kind)?;
        if id == header.zone
            || !pinned(header, &defined, &new.kind)
            || crate::kinds::defined::is_definition(old.kind.as_str())
            || crate::kinds::defined::is_definition(new.kind.as_str())
        {
            return Ok(None);
        }
        if old.parent != new.parent || old.slot != new.slot {
            moved.insert(id, new.parent);
        }
        validate_node(header, &defined, id, &new)?;
        out.push((i, Value::Array(vec![id.to_value(), r[1].clone()])));
    }
    let made: BTreeSet<Id> = added.iter().map(|(_, id, _)| *id).collect();
    let gone: BTreeSet<Id> = removed.iter().map(|(_, id, _)| *id).collect();
    let live = |id: Id| -> R<bool> {
        Ok(made.contains(&id) || (!gone.contains(&id) && row_index(rows, id)?.is_some()))
    };
    // No node is moved into a node gone, and none (live, opaque or flying) is left in one.
    if moved.values().any(|p| p.is_some_and(|p| gone.contains(&p))) {
        return Ok(None);
    }
    if !gone.is_empty() {
        let mut f = frames.borrow_mut();
        if f.is_none() {
            *f = Some(Frames::of(state, header.zone)?);
        }
        let f = f.as_ref().expect("built");
        // A node gone with what is under it: each of its children, live, opaque or flying, is gone too.
        if gone.iter().any(|id| {
            f.children
                .get(id)
                .is_some_and(|c| c.iter().any(|c| !gone.contains(c)))
        }) {
            return Ok(None);
        }
    }
    // A node made goes into a frame the state already holds (live or opaque) or one made with it: one made inside a
    // private node made with it brings that node's opaque row too, which the whole path works out.
    for (_, id, _) in &added {
        match moved.get(id).copied().flatten() {
            Some(p) if live(p)? || row_index(arr(field(m, 8)?)?, p)?.is_some() => {}
            _ => return Ok(None),
        }
    }
    if !moved.is_empty() {
        let mut f = frames.borrow_mut();
        if f.is_none() {
            *f = Some(Frames::of(state, header.zone)?);
        }
        if !f.as_ref().is_some_and(|f| f.allow(&moved)) {
            return Ok(None);
        }
    }
    let links = match delta.get(&3) {
        None => None,
        Some(d) => {
            let mut l = pairs(field(m, 3)?)?;
            let mut ids = BTreeSet::new();
            for row in arr(d)? {
                let r = arr(row)?;
                if !(1..=2).contains(&r.len()) {
                    return Ok(None);
                }
                let id = read_id(&r[0])?;
                if !ids.insert(id) {
                    return Ok(None);
                }
                if r.len() == 1 {
                    if l.remove(&id).is_none() {
                        return Ok(None);
                    }
                    continue;
                }
                // The link checks of `validate`, on this row alone: public, and its owning end a live node.
                let Ok(link) = LinkState::read(&r[1]) else {
                    return Ok(None);
                };
                if !public(link.audience)
                    || !live(link.ends[usize::from(link.owner == End::Second)])?
                {
                    return Ok(None);
                }
                l.insert(id, r[1].clone());
            }
            Some(paired(l))
        }
    };
    let timers = match delta.get(&6) {
        None => None,
        Some(d) => {
            let mut t = pairs(field(m, 6)?)?;
            let mut ids = BTreeSet::new();
            let opaque = arr(field(m, 8)?)?;
            for row in arr(d)? {
                let r = arr(row)?;
                if !(1..=2).contains(&r.len()) {
                    return Ok(None);
                }
                let id = read_id(&r[0])?;
                if !ids.insert(id) {
                    return Ok(None);
                }
                if r.len() == 1 {
                    if t.remove(&id).is_none() {
                        return Ok(None);
                    }
                    continue;
                }
                // The timer checks of `validate`, on this row alone: its owner is a node of the state.
                let tm = map(&r[1])?;
                let owner = read_id(field(tm, 1)?)?;
                if tm.len() != 3
                    || (!live(owner)?
                        && row_index(opaque, owner)?.is_none()
                        && !pairs(field(m, 4)?)?.values().any(|f| {
                            map(f)
                                .and_then(|f| pairs(field(f, 5)?))
                                .is_ok_and(|n| n.contains_key(&owner))
                        }))
                {
                    return bad("timer owner");
                }
                super::read_int(tm.get(&2), "timer due")?;
                if !matches!(tm.get(&3), Some(Value::Text(_))) {
                    return bad("timer name");
                }
                t.insert(id, r[1].clone());
            }
            Some(paired(t))
        }
    };
    if !gone.is_empty() {
        // The links and timers left: none owned by a node gone (`validate`'s owner checks).
        for row in arr(links.as_ref().map_or_else(|| field(m, 3), Ok)?)? {
            let r = arr(row)?;
            let Some(Ok(link)) = r.get(1).map(LinkState::read) else {
                return Ok(None);
            };
            if gone.contains(&link.ends[usize::from(link.owner == End::Second)]) {
                return Ok(None);
            }
        }
        for row in arr(timers.as_ref().map_or_else(|| field(m, 6), Ok)?)? {
            let r = arr(row)?;
            let Some(t) = r.get(1) else {
                return Ok(None);
            };
            if gone.contains(&read_id(field(map(t)?, 1)?)?) {
                return Ok(None);
            }
        }
    }
    Ok(Some(Plan {
        v1: v1.clone(),
        rows: out,
        added: added.into_iter().map(|(at, _, row)| (at, row)).collect(),
        added_in: false,
        removed,
        timers,
        links,
        moved: moved.into_iter().collect(),
    }))
}

/// [`digest`] of `state` with `plan` in place of what it replaces (#3799), each node row (key 2) from its encoding in
/// `enc`: the same bytes hashed in pieces, so a part that moves a few nodes encodes only their rows.
fn streamed_digest(state: &Value, enc: &[Vec<u8>], plan: Option<&Plan>) -> R<Vec<u8>> {
    streamed_digest_in(Some(FORMAT), state, enc, plan)
}

/// [`streamed_digest`] in the digest of a generation of `format` ([`digest_in`]).
fn streamed_digest_in(
    format: Option<u64>,
    state: &Value,
    enc: &[Vec<u8>],
    plan: Option<&Plan>,
) -> R<Vec<u8>> {
    if bucketed(format) {
        streamed_bucketed(state, enc, plan)
    } else {
        streamed_whole(state, enc, plan)
    }
}

/// [`digest`] of `state` with `plan` in place, each node row from its encoding in `enc` (or the plan's row): the rows
/// put into their buckets one by one, in the order [`streamed_whole`] hashes them.
fn streamed_bucketed(state: &Value, enc: &[Vec<u8>], plan: Option<&Plan>) -> R<Vec<u8>> {
    let m = map(state)?;
    if m.len() != 8 || m.keys().any(|k| ![1, 2, 3, 4, 6, 7, 8, 9].contains(k)) {
        return bad("public projection fields");
    }
    let mut b = Buckets::new();
    for (slot, k) in KEYED.iter().enumerate() {
        let v = field(m, *k)?;
        match (*k, plan) {
            // Rows out of id order, as they stand (#8967): a plan is made only for a state in id order.
            (2, None) if !in_id_order(arr(v)?) => b.rows(slot, v)?,
            (2, _) => {
                let rows = arr(v)?;
                if rows.len() != enc.len() {
                    return bad("row encodings");
                }
                let over: BTreeMap<usize, &Value> = plan
                    .map(|p| p.rows.iter().map(|(i, v)| (*i, v)).collect())
                    .unwrap_or_default();
                let added: &[(usize, Value)] = plan.map_or(&[], |p| &p.added);
                let gone: BTreeSet<usize> = plan.map_or_else(BTreeSet::new, |p| {
                    p.removed.iter().map(|(at, ..)| *at).collect()
                });
                let mut made = added.iter().peekable();
                for (i, e) in enc.iter().enumerate() {
                    while let Some((_, row)) = made.next_if(|(at, _)| *at == i) {
                        b.row(slot, id_value(row)?.0, &encoded(row)?)?;
                    }
                    if gone.contains(&i) {
                        continue;
                    }
                    match over.get(&i) {
                        Some(row) => b.row(slot, id_value(row)?.0, &encoded(row)?)?,
                        None => b.row(slot, id_value(&rows[i])?.0, e)?,
                    }
                }
                for (_, row) in made {
                    b.row(slot, id_value(row)?.0, &encoded(row)?)?;
                }
            }
            (
                6,
                Some(Plan {
                    timers: Some(t), ..
                }),
            ) => b.rows(slot, t)?,
            (3, Some(Plan { links: Some(l), .. })) => b.rows(slot, l)?,
            _ => b.rows(slot, v)?,
        }
    }
    let next = match plan {
        Some(p) => encoded(&p.v1)?,
        None => encoded(field(m, 1)?)?,
    };
    Ok(b.finish(&next, &encoded(field(m, 7)?)?))
}

/// [`whole_digest`] of `state` with `plan` in place (#3799): the generations before #8923.
fn streamed_whole(state: &Value, enc: &[Vec<u8>], plan: Option<&Plan>) -> R<Vec<u8>> {
    use crate::encode::head;
    let m = map(state)?;
    let over: BTreeMap<usize, &Value> = plan
        .map(|p| p.rows.iter().map(|(i, v)| (*i, v)).collect())
        .unwrap_or_default();
    let mut h = Sha256::new();
    h.update(&head(5, m.len() as u64));
    for (k, v) in m {
        h.update(&head(0, *k));
        match (*k, plan) {
            (1, Some(p)) => h.update(&encoded(&p.v1)?),
            (2, _) => {
                let rows = arr(v)?;
                if rows.len() != enc.len() {
                    return bad("row encodings");
                }
                // The rows a delta makes go before the old row whose index they carry (T-late).
                let added: &[(usize, Value)] = plan.map_or(&[], |p| &p.added);
                // The rows of the nodes a delta takes out are left out.
                let gone: BTreeSet<usize> = plan.map_or_else(BTreeSet::new, |p| {
                    p.removed.iter().map(|(at, ..)| *at).collect()
                });
                h.update(&head(4, (rows.len() + added.len() - gone.len()) as u64));
                let mut made = added.iter().peekable();
                for (i, e) in enc.iter().enumerate() {
                    while let Some((_, row)) = made.next_if(|(at, _)| *at == i) {
                        h.update(&encoded(row)?);
                    }
                    if gone.contains(&i) {
                        continue;
                    }
                    match over.get(&i) {
                        Some(v) => h.update(&encoded(v)?),
                        None => h.update(e),
                    }
                }
                for (_, row) in made {
                    h.update(&encoded(row)?);
                }
            }
            (
                6,
                Some(Plan {
                    timers: Some(t), ..
                }),
            ) => h.update(&encoded(t)?),
            (3, Some(Plan { links: Some(l), .. })) => h.update(&encoded(l)?),
            _ => h.update(&encoded(v)?),
        }
    }
    Ok(h.finish().to_vec())
}

// Legacy validated projections may retain unsorted array rows. Binary-search plans require
// sorted live/opaque ids; the whole path preserves acceptance and canonicalizes changed rows. The projection reader and
// the public player (#9027) both play a state out of order whole.
fn rows_in_id_order(state: &Value) -> R<bool> {
    for key in [2, 8] {
        let mut previous = None;
        for row in arr(field(map(state)?, key)?)? {
            let id = read_id(&arr(row)?[0])?;
            if previous.is_some_and(|p| p >= id) {
                return Ok(false);
            }
            previous = Some(id);
        }
    }
    Ok(true)
}

/// A projection's keyed fields as a reader keeps them beside its state: each row's encoding in its bucket, with the
/// bucket's hash ([`Keyed`]), so the digest after a change hashes the buckets of the rows it changed and no others.
struct KeptRows([Keyed; KEYED.len()]);

impl KeptRows {
    /// The rows of `state`; none when a keyed field is out of id order, which the buckets do not bind ([`digest`]).
    fn of(state: &Value) -> R<Option<KeptRows>> {
        let m = map(state)?;
        let mut kept = KEYED.map(|_| Keyed::new());
        for (k, rows) in KEYED.iter().zip(&mut kept) {
            let mut previous = None;
            for row in arr(field(m, *k)?)? {
                let (id, _) = id_value(row)?;
                if previous.replace(id).is_some_and(|p| p >= id) {
                    return Ok(None);
                }
                rows.insert(id, row_encoding(row)?);
            }
        }
        Ok(Some(KeptRows(kept)))
    }
    /// Takes in the keyed rows of `delta`: `[id, value]` is `id`'s row from now on, `[id]` takes it out.
    fn take(&mut self, delta: &BTreeMap<u64, Value>) -> R<()> {
        for (k, rows) in KEYED.iter().zip(&mut self.0) {
            for row in delta.get(k).map(arr).transpose()?.unwrap_or(&[]) {
                match arr(row)? {
                    [id] => {
                        rows.remove(&read_id(id)?);
                    }
                    [id, _] => {
                        rows.insert(read_id(id)?, row_encoding(row)?);
                    }
                    _ => return bad("delta row shape"),
                }
            }
        }
        Ok(())
    }
    /// [`digest`] of the projection with these rows, `next` its field 1 and `time` its field 7.
    fn digest(&self, next: &Value, time: &Value) -> R<Vec<u8>> {
        let hashes = self.0.iter().map(Keyed::hash);
        Ok(digest_top(&encoded(next)?, &encoded(time)?, hashes))
    }
}

/// The encoding of a keyed `row` as it stands in a projection, two containers down.
fn row_encoding(row: &Value) -> R<Vec<u8>> {
    let mut b = Vec::new();
    crate::encode::encode_into(&mut b, row, 2).map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })?;
    Ok(b)
}

/// Read-only history observation state. It uses the stream reader's validated plans, without inventing a stream part
/// or relaxing the genuine history cursor checks. The digest after each change is worked out from the rows it changed
/// and the kept hashes of all others; [`ProjectionReader::whole`] checks the state itself, once, at the end.
/// Unsupported deltas use whole validation.
pub struct ProjectionReader<'a> {
    header: &'a Header,
    state: Value,
    digest: Vec<u8>,
    /// The state's rows; none when they are out of id order, and after a refusal, so the next change works them out
    /// again from the state, which a refusal leaves as it was.
    kept: Option<KeptRows>,
    ordered: bool,
    frames: std::cell::RefCell<Option<Frames>>,
    pub fast_rows: usize,
    pub whole_rows: usize,
}
impl<'a> ProjectionReader<'a> {
    pub fn new(header: &'a Header, state: Value) -> R<Self> {
        validate(header, &state)?;
        let kept = KeptRows::of(&state)?;
        Ok(Self {
            header,
            digest: match &kept {
                Some(kept) => kept.digest(field(map(&state)?, 1)?, field(map(&state)?, 7)?)?,
                None => digest(&state)?,
            },
            ordered: rows_in_id_order(&state)?,
            state,
            kept,
            frames: std::cell::RefCell::new(None),
            fast_rows: 0,
            whole_rows: 0,
        })
    }
    pub fn state(&self) -> &Value {
        &self.state
    }
    pub fn digest(&self) -> &[u8] {
        &self.digest
    }
    /// Whether the state itself, hashed whole, has the digest its changes led to.
    pub fn whole(&self) -> R<()> {
        if digest(&self.state)? != self.digest {
            return bad("history observation result digest");
        }
        Ok(())
    }
    /// Atomically accept an integrity-bound history row. Returns true for the cached plan path.
    pub fn apply(&mut self, delta: &Value, before: &[u8], after: &[u8], sequence: u64) -> R<bool> {
        if before != self.digest
            || !matches!(map(&self.state)?.get(&1),Some(Value::Uint(v)) if *v<=sequence)
            || !matches!(map(delta)?.get(&1),Some(Value::Uint(v)) if sequence.checked_add(1)==Some(*v))
        {
            return bad("history observation prior digest or sequence");
        }
        let expanded_delta;
        let delta = if map(delta)?.contains_key(&FIELD_ROWS) {
            expanded_delta = expanded(&self.state, delta)?;
            &expanded_delta
        } else {
            delta
        };
        let plan = if self.ordered {
            in_place(self.header, &self.state, map(delta)?, &self.frames)?
        } else {
            None
        };
        // Taken out here and put back once the change is in.
        let mut kept = match self.kept.take() {
            Some(kept) => Some(kept),
            None => KeptRows::of(&self.state)?,
        };
        if let Some(mut plan) = plan {
            let m = map(&self.state)?;
            let actual = match &mut kept {
                Some(kept) => {
                    kept.take(map(delta)?)?;
                    kept.digest(&plan.v1, field(m, 7)?)?
                }
                None => {
                    let enc: Vec<Vec<u8>> =
                        arr(field(m, 2)?)?.iter().map(encoded).collect::<R<_>>()?;
                    streamed_digest(&self.state, &enc, Some(&plan))?
                }
            };
            if actual != after {
                return bad("history observation result digest");
            }
            plan.swap(&mut self.state);
            if let Some(f) = self.frames.borrow_mut().as_mut() {
                for (id, to) in &plan.moved {
                    f.reparent(*id, *to);
                }
                for (_, id, _) in &plan.removed {
                    f.remove(*id);
                }
            }
            self.kept = kept;
            self.digest = actual;
            self.fast_rows += 1;
            Ok(true)
        } else {
            let next = applied(self.header, &self.state, delta)?;
            let m = map(&next)?;
            let actual = match &mut kept {
                Some(kept) => {
                    kept.take(map(delta)?)?;
                    kept.digest(field(m, 1)?, field(m, 7)?)?
                }
                None => digest(&next)?,
            };
            if actual != after {
                return bad("history observation result digest");
            }
            self.ordered = rows_in_id_order(&next)?;
            self.state = next;
            self.kept = kept;
            self.digest = actual;
            self.frames.replace(None);
            self.whole_rows += 1;
            Ok(false)
        }
    }
}

/// A whole part's old node rows and next ones (#6011): in id order, walked in step; otherwise by id, as `pairs` reads
/// them.
enum NodeRows<'a> {
    Ordered(&'a [Value], &'a [Value]),
    Keyed(BTreeMap<Id, &'a Value>, BTreeMap<Id, &'a Value>),
}
impl NodeRows<'_> {
    /// Whether the old rows (`old`) or the next ones hold a row for `id`.
    fn has(&self, id: Id, old: bool) -> R<bool> {
        match (self, old) {
            (NodeRows::Ordered(rows, _), true) | (NodeRows::Ordered(_, rows), false) => {
                Ok(row_index(rows, id)?.is_some())
            }
            (NodeRows::Keyed(nodes, _), true) | (NodeRows::Keyed(_, nodes), false) => {
                Ok(nodes.contains_key(&id))
            }
        }
    }
    /// `f` for each id whose row is not the same in both: one made, one gone, or one changed.
    fn each_changed(&self, mut f: impl FnMut(Id) -> R<()>) -> R<()> {
        match self {
            NodeRows::Keyed(old, new) => {
                for id in old.keys().chain(new.keys()) {
                    if old.get(id) != new.get(id) {
                        f(*id)?;
                    }
                }
            }
            NodeRows::Ordered(old, new) => {
                let (mut i, mut j) = (0, 0);
                while i < old.len() || j < new.len() {
                    let a = old.get(i).map(id_value).transpose()?;
                    let b = new.get(j).map(id_value).transpose()?;
                    match (a, b) {
                        (Some((x, v)), Some((y, w))) if x == y => {
                            if v != w {
                                f(x)?;
                            }
                            i += 1;
                            j += 1;
                        }
                        (Some((x, _)), Some((y, _))) if x > y => {
                            f(y)?;
                            j += 1;
                        }
                        (Some((x, _)), _) => {
                            f(x)?;
                            i += 1;
                        }
                        (None, Some((y, _))) => {
                            f(y)?;
                            j += 1;
                        }
                        (None, None) => break,
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct PublicPlayer {
    header: Header,
    baseline: Vec<u8>,
    state: Value,
    /// The state's digest in its generation's format ([`digest_in`]), kept with it (#3799): a part's prior digest is
    /// checked against it, not worked out again.
    digest: Vec<u8>,
    /// The generation's baseline format, which names its digest (#8923).
    format: Option<u64>,
    /// Each node row's encoding (key 2), once worked out, kept as rows change in place (#3799).
    enc: Option<Vec<Vec<u8>>>,
    /// Each live node's link rows as a node query lists them, by node, once worked out (#3799): links change only in
    /// a part played whole, which drops it.
    incident: std::cell::RefCell<Option<BTreeMap<Id, Vec<Value>>>>,
    /// Each node's frame, once worked out, kept as nodes move in place (#4192).
    frames: std::cell::RefCell<Option<Frames>>,
    next: u64,
    changed: BTreeMap<Id, u64>,
    samples: Vec<HandOff>,
    events: Vec<Value>,
    record: u64,
    /// `digest` is the newest part's claim, not yet worked out from `state` (parts played deferred, #3822).
    unverified: bool,
    /// Whether the state's node and opaque rows are in id order, as an in-place plan's binary search needs (#9027): a
    /// state out of order (a baseline no writer makes, but one [`validate`] takes) is played whole, as the projection
    /// reader plays it, never updated in place.
    ordered: bool,
}
impl PublicPlayer {
    pub fn start(header: &[u8], baseline: &[u8]) -> R<Self> {
        let header = Header::read(header)?;
        let mut m = read_map(baseline, "public baseline")?;
        let format = uint(field(&m, 1)?)?;
        // #9486: a format this build does not read is said by its number, before anything else of the baseline is
        // looked at: a later format may hold other fields.
        if ![PLAIN_FORMAT, PACKED_FORMAT, FORMAT, FAR_FORMAT].contains(&format) {
            return refuse(
                UNREAD_FORMAT,
                format!(
                    "baseline format {format}: this build reads {PLAIN_FORMAT} to {FAR_FORMAT}"
                ),
            );
        }
        if m.len() != 4 || bytes(field(&m, 2)?)? != header.hash().to_bytes() {
            return bad("baseline identity");
        }
        // The state is taken out of the decoded baseline, not copied (#6011).
        let state = m.remove(&3).ok_or_else(|| field(&m, 3).unwrap_err())?;
        validate(&header, &state)?;
        let version = uint(field(map(&state)?, 1)?)?;
        let changed = pair_refs(field(map(&state)?, 2)?)?
            .into_keys()
            .map(|i| (i, version))
            .collect();
        let ordered = rows_in_id_order(&state)?;
        Ok(Self {
            header,
            baseline: sha256(baseline).to_vec(),
            digest: digest_in(Some(format), &state)?,
            format: Some(format),
            enc: None,
            incident: std::cell::RefCell::new(None),
            frames: std::cell::RefCell::new(None),
            state,
            next: 0,
            changed,
            samples: Vec::new(),
            events: Vec::new(),
            record: uint(field(&m, 4)?)?,
            unverified: false,
            ordered,
        })
    }
    pub fn state(&self) -> &Value {
        &self.state
    }
    /// The digest of [`PublicPlayer::state`].
    pub fn digest(&self) -> &[u8] {
        &self.digest
    }
    /// Whether the state holds a live node row for `id`.
    pub fn holds(&self, id: Id) -> R<bool> {
        Ok(row_index(arr(field(map(&self.state)?, 2)?)?, id)?.is_some())
    }
    /// [`PublicPlayer::row_delta`] of `rows` alone, to be told and never played: the root's own row (its sky, its weather)
    /// is among them too, which a part that is played in place leaves to the whole cut.
    pub fn told_delta(
        &self,
        next: u64,
        mut rows: Vec<(Id, Option<Value>)>,
        made: &BTreeSet<Id>,
    ) -> R<Option<Value>> {
        let zone = self.header.zone;
        let root = rows.iter().position(|(id, _)| *id == zone);
        let root = root.map(|i| rows.swap_remove(i).1);
        let delta = self.row_delta(next, rows, Vec::new(), Vec::new(), made)?;
        let (Some(root), Some(Value::Map(mut delta))) = (root, delta.clone()) else {
            return Ok(delta);
        };
        let live = arr(field(map(&self.state)?, 2)?)?;
        let (Some(v), Some(i)) = (root, row_index(live, zone)?) else {
            return Ok(None);
        };
        if arr(&live[i])?[1] != v {
            validate_node(&self.header, &BTreeSet::new(), zone, &NodeState::read(&v)?)?;
            let mut told = match delta.remove(&2) {
                Some(Value::Array(told)) => told,
                _ => Vec::new(),
            };
            told.insert(0, Value::Array(vec![zone.to_value(), v]));
            delta.insert(2, Value::Array(told));
        }
        Ok(Some(Value::Map(delta)))
    }
    /// The delta from the state to one at version `next` whose node rows `rows`, timers `timers` and links `links` (by
    /// id; `None`, gone) replace the live ones, those equal to the live ones left out (#3799, #4192): as [`context`]
    /// works it out from the two whole states. A node row `None` is a node taken out: its row gone when the state holds
    /// it, else nothing (one never public). A row of a node not live here is a node made (T-late) only when its id
    /// is in `made`, the nodes the caller's cut made, any link or timer on them among `links` and `timers` (set in the
    /// same cut: an activity offered, its node and its member link); any other is a node that comes back (out of a
    /// closed container, #3948) with rows this delta does not hold. None when it cannot be played in place (such a
    /// row, a frame walk `validate` would refuse, no new version); the caller then works it out whole.
    pub fn row_delta(
        &self,
        next: u64,
        mut rows: Vec<(Id, Option<Value>)>,
        timers: Vec<(Id, Option<Value>)>,
        links: Vec<(Id, Option<Value>)>,
        made: &BTreeSet<Id>,
    ) -> R<Option<Value>> {
        if next == self.version() {
            return Ok(None);
        }
        rows.sort_by_key(|(id, _)| *id);
        let live = arr(field(map(&self.state)?, 2)?)?;
        let mut changed = Vec::new();
        for (id, v) in rows {
            match (row_index(live, id)?, v) {
                (Some(i), Some(v)) if arr(&live[i])?[1] != v => {
                    changed.push(Value::Array(vec![id.to_value(), v]));
                }
                (Some(_), Some(_)) | (None, None) => {}
                (Some(_), None) => changed.push(Value::Array(vec![id.to_value()])),
                (None, Some(v)) if made.contains(&id) => {
                    changed.push(Value::Array(vec![id.to_value(), v]));
                }
                (None, Some(_)) => return Ok(None),
            }
        }
        let mut delta = BTreeMap::from([(1, Value::Uint(next))]);
        if !changed.is_empty() {
            delta.insert(2, Value::Array(changed));
        }
        // Timers set, changed or cleared: a row each that differs, in id order, as `context` finds them.
        let live = pairs(field(map(&self.state)?, 6)?)?;
        let mut t: Vec<Value> = timers
            .into_iter()
            .filter(|(id, v)| live.get(id) != v.as_ref())
            .map(|(id, v)| {
                let mut row = vec![id.to_value()];
                row.extend(v);
                (id, Value::Array(row))
            })
            .collect::<BTreeMap<Id, Value>>()
            .into_values()
            .collect();
        if !t.is_empty() {
            delta.insert(6, Value::Array(std::mem::take(&mut t)));
        }
        // Links added, changed or removed (#4192): the same, by id.
        if !links.is_empty() {
            let live = pairs(field(map(&self.state)?, 3)?)?;
            let l: Vec<Value> = links
                .into_iter()
                .filter(|(id, v)| live.get(id) != v.as_ref())
                .map(|(id, v)| {
                    let mut row = vec![id.to_value()];
                    row.extend(v);
                    (id, Value::Array(row))
                })
                .collect::<BTreeMap<Id, Value>>()
                .into_values()
                .collect();
            if !l.is_empty() {
                delta.insert(3, Value::Array(l));
            }
        }
        // A row the in-place checks refuse is left to the whole cut, which decides (#3697: a producer then leaves out
        // what it cannot place).
        if !self.ordered
            || !matches!(
                in_place(&self.header, &self.state, &delta, &self.frames),
                Ok(Some(_))
            )
        {
            return Ok(None);
        }
        Ok(Some(Value::Map(delta)))
    }
    /// The digest of the state `delta` (from [`PublicPlayer::row_delta`]) would make, the state left as it is.
    pub fn digest_with(&mut self, delta: &Value) -> R<Vec<u8>> {
        if !self.ordered {
            return bad("not an in-place delta");
        }
        let Some(plan) = in_place(&self.header, &self.state, map(delta)?, &self.frames)? else {
            return bad("not an in-place delta");
        };
        self.encodings()?;
        streamed_digest_in(
            self.format,
            &self.state,
            self.enc.as_deref().unwrap_or_default(),
            Some(&plan),
        )
    }
    /// The node rows' encodings, worked out once for a state played whole.
    fn encodings(&mut self) -> R<&[Vec<u8>]> {
        if self.enc.is_none() {
            let rows = arr(field(map(&self.state)?, 2)?)?;
            self.enc = Some(rows.iter().map(encoded).collect::<R<_>>()?);
        }
        Ok(self.enc.as_deref().unwrap_or_default())
    }
    pub fn version(&self) -> u64 {
        uint(&map(&self.state).expect("validated state")[&1]).expect("validated version")
    }
    pub fn next(&self) -> u64 {
        self.next
    }
    pub fn record(&self) -> u64 {
        self.record
    }
    pub fn samples(&self) -> &[HandOff] {
        &self.samples
    }
    pub fn events(&self) -> &[Value] {
        &self.events
    }
    pub fn hash(&self) -> R<Vec<u8>> {
        digest_in(self.format, &self.state)
    }
    /// The state's digest as a generation of `format` works it out ([`digest_in`]): a writer rolling over into a
    /// generation of another format checks the state is the same in the old one's digest (#8923).
    pub fn hash_in(&self, format: Option<u64>) -> R<Vec<u8>> {
        digest_in(format, &self.state)
    }
    pub fn play(&mut self, bytes_: &[u8]) -> R<Played> {
        self.play_digest(bytes_, true)
    }
    /// [`PublicPlayer::play`] without working out the next state's digest (#3822): every check but that one, the
    /// part's claimed result digest kept as the state's, so the next part's prior digest still has to match it. A
    /// joiner far behind plays the parts it will not show this way, then [`PublicPlayer::verify`] (or the next part
    /// played checked) works out the digest of the state they made and refuses it unless it is the newest claimed one.
    pub fn play_deferred(&mut self, bytes_: &[u8]) -> R<Played> {
        self.play_digest(bytes_, false)
    }
    /// Continues on the stream's next generation (#3825) without fetching its baseline, which holds this very
    /// state: the handoff's `digest` must be this state's (worked out now if parts were played deferred). The new
    /// generation's parts are then bound to `generation`, its baseline's SHA-256, and numbered from 0; the first one's
    /// prior digest is this state's, so a wrong generation or state is still refused at the first part.
    pub fn cross(&mut self, generation: &[u8], digest: &[u8]) -> R<()> {
        self.verify()?;
        if generation.len() != 32 || self.digest != digest {
            return refuse("stream-handoff-state", "the handoff is not of this state");
        }
        self.baseline = generation.to_vec();
        self.next = 0;
        Ok(())
    }
    /// Goes on as [`PublicPlayer::start`] would from the baseline a writer has just made of this very state (#8092):
    /// `generation` is that baseline's SHA-256 and `record` its record. The state and its digest stay, neither decoded
    /// nor worked out again; all else is as a start leaves it, so the next part is cut and checked as a new viewer
    /// plays it: every node last changed at the baseline's version (a viewer that crosses knows more), nothing sampled
    /// yet, and nothing worked out from the state kept.
    pub fn go_on(&mut self, generation: &[u8], digest: &[u8], record: u64) -> R<()> {
        let version = self.version();
        let changed = arr(field(map(&self.state)?, 2)?)?
            .iter()
            .map(|row| Ok((read_id(&arr(row)?[0])?, version)))
            .collect::<R<_>>()?;
        self.cross(generation, digest)?;
        self.changed = changed;
        self.samples = Vec::new();
        self.events = Vec::new();
        self.record = record;
        self.enc = None;
        self.incident.replace(None);
        self.frames.replace(None);
        Ok(())
    }
    /// Works out the state's digest when parts were played deferred since it was last worked out, and refuses the
    /// state (`stream-digest`) unless it is the digest the newest part claimed.
    pub fn verify(&mut self) -> R<()> {
        if !self.unverified {
            return Ok(());
        }
        let actual = match self.enc.as_deref() {
            Some(enc) => streamed_digest_in(self.format, &self.state, enc, None)?,
            None => digest_in(self.format, &self.state)?,
        };
        if actual != self.digest {
            return refuse(
                "stream-digest",
                "the parts played deferred do not make the claimed state",
            );
        }
        self.unverified = false;
        Ok(())
    }
    fn play_digest(&mut self, bytes_: &[u8], check: bool) -> R<Played> {
        let sp = StreamPart::read(bytes_)?;
        if sp.number != self.next {
            return refuse("stream-gap", "public part number");
        }
        let wire = read_map(bytes_, "public part")?;
        let mut c = read_context(bytes(field(&wire, 10)?)?)?;
        if let Some(d) = c.get(&5)
            && map(d)?.contains_key(&FIELD_ROWS)
        {
            let d = expanded(&self.state, d)?;
            c.insert(5, d);
        }
        if c.len() != 8
            || uint(field(&c, 1)?)? != CONTEXT
            || bytes(field(&c, 2)?)? != self.baseline
            || bytes(field(&c, 3)?)? != self.digest
        {
            return bad("context identity or prior digest");
        }
        let record = uint(field(&c, 6)?)?;
        if record <= self.record {
            return bad("physical cursor does not advance");
        }
        let old_version = self.version();
        let flying = flying_ids(&self.state)?;
        // In place (#3799, #4192): a delta of the version and rows of live nodes, links and timers, no node coming or
        // going and no flight changing, is checked row by row (a moved node with the frames under it), and its rows
        // are swapped into the state, swapped back on any refusal.
        // Only on a state in id order (#9027): its rows are found by a binary search.
        let plan = match self.ordered {
            true => in_place(&self.header, &self.state, map(field(&c, 5)?)?, &self.frames)?,
            false => None,
        };
        let whole = match &plan {
            Some(_) => None,
            None => Some(self.whole_next(&c)?),
        };
        let mut plan = plan;
        let in_place_digest = match &plan {
            _ if !check => Some(bytes(field(&c, 4)?)?.to_vec()),
            Some(p) => {
                self.encodings()?;
                let enc = self.enc.as_deref().unwrap_or_default();
                Some(streamed_digest_in(self.format, &self.state, enc, Some(p))?)
            }
            None => None,
        };
        if let Some(p) = plan.as_mut() {
            p.swap(&mut self.state);
        }
        let r = self.check_next(
            &sp,
            &c,
            whole.as_ref(),
            plan.as_ref(),
            in_place_digest,
            old_version,
            &flying,
        );
        match (r, whole) {
            (Ok((digest, changes, part, version)), whole) => {
                match (whole, &plan) {
                    (Some(w), _) => {
                        self.ordered = rows_in_id_order(&w)?;
                        self.state = w;
                        self.enc = None;
                        self.incident.replace(None);
                        self.frames.replace(None);
                    }
                    (None, Some(p)) => {
                        if let Some(enc) = self.enc.as_mut() {
                            p.encodings_after(enc, &self.state)?;
                        }
                        if p.links.is_some() || !p.removed.is_empty() {
                            self.incident.replace(None);
                        }
                        if let Some(f) = self.frames.borrow_mut().as_mut() {
                            for (id, to) in &p.moved {
                                f.reparent(*id, *to);
                            }
                            for (_, id, _) in &p.removed {
                                f.remove(*id);
                            }
                        }
                    }
                    (None, None) => {}
                }
                self.digest = digest;
                self.unverified = !check;
                self.finish(sp, part, changes, record, version)
            }
            (Err(e), _) => {
                if let Some(p) = plan.as_mut() {
                    p.swap(&mut self.state);
                }
                Err(e)
            }
        }
    }

    /// The next state as a whole, checked whole: the delta's fields, each keyed one merged with the old rows, and a
    /// copy of each field it does not carry (#6011: the old state is not copied whole first).
    fn whole_next(&self, c: &BTreeMap<u64, Value>) -> R<Value> {
        let old = map(&self.state)?;
        let mut next = BTreeMap::new();
        for (k, v) in map(field(c, 5)?)? {
            let value = if [2, 3, 4, 6, 8, 9].contains(k) {
                merged(field(old, *k)?, v)?
            } else {
                v.clone()
            };
            next.insert(*k, value);
        }
        for (k, v) in old {
            next.entry(*k).or_insert_with(|| v.clone());
        }
        let next = Value::Map(next);
        validate(&self.header, &next)?;
        Ok(next)
    }

    /// The checks of a part against its next state (`whole`, or the state with `undo`'s rows swapped in): its digest,
    /// its entries and gaps, its duplicates and its change versions. Its digest, versions, part and version.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn check_next(
        &self,
        sp: &StreamPart,
        c: &BTreeMap<u64, Value>,
        whole: Option<&Value>,
        old: Option<&Plan>,
        in_place_digest: Option<Vec<u8>>,
        old_version: u64,
        flying: &BTreeSet<Id>,
    ) -> R<(Vec<u8>, BTreeMap<Id, u64>, Part, u64)> {
        let next = whole.unwrap_or(&self.state);
        let next_digest = match in_place_digest {
            Some(d) => d,
            None => digest_in(self.format, next)?,
        };
        if bytes(field(c, 4)?)? != next_digest || sp.hash.as_deref() != Some(bytes(field(c, 4)?)?) {
            return bad("context result digest");
        }
        let version = uint(field(map(next)?, 1)?)?;
        // Only the state digest is deferred: samples and events still come from a fully checked public Part.
        let part = self.check_effects(sp, c, old_version, version)?;
        // Whole: the old state's node rows and the next's, walked in step in id order (#6011), or by id through
        // `pairs` when either is not in id order. In place: the same ids before and after, and the swapped rows.
        let both = match whole {
            Some(next) => {
                let old_rows = arr(field(map(&self.state)?, 2)?)?;
                let new_rows = if in_id_order(old_rows) {
                    Some(arr(field(map(next)?, 2)?)?).filter(|rows| in_id_order(rows))
                } else {
                    None
                };
                Some(match new_rows {
                    Some(new_rows) => NodeRows::Ordered(old_rows, new_rows),
                    None => NodeRows::Keyed(
                        pair_refs(field(map(&self.state)?, 2)?)?,
                        pair_refs(field(map(next)?, 2)?)?,
                    ),
                })
            }
            None => None,
        };
        let rows = arr(field(map(next)?, 2)?)?;
        let has = |id: &Id, old: bool| match &both {
            Some(b) => b.has(*id, old),
            None if old => Ok(false),
            None => row_index(rows, *id).map(|i| i.is_some()),
        };
        // In place, a node gone was in the old state and is not in the next.
        let gone: BTreeSet<Id> = match (whole, old) {
            (None, Some(p)) => p.removed.iter().map(|(_, id, _)| *id).collect(),
            _ => BTreeSet::new(),
        };
        let mut changes = BTreeMap::new();
        for row in arr(field(c, 8)?)? {
            let row = arr(row)?;
            if row.len() != 2 {
                return bad("change version shape");
            };
            let id = read_id(&row[0])?;
            let v = uint(&row[1])?;
            let (was, is) = (has(&id, true)? || gone.contains(&id), has(&id, false)?);
            let reenters = !was && is && flying.contains(&id);
            // Return/Settle need not touch each carried child. A checkpoint-restored flying child has
            // canonical fallback zero; a previously observed child retains its exact known version.
            let retained = reenters && v == self.changed.get(&id).copied().unwrap_or(0);
            if (!was && !is)
                || (v <= old_version && !retained)
                || v > version
                || changes.insert(id, v).is_some()
            {
                return bad("unauthorized change version");
            }
        }
        if let Some(b) = &both {
            b.each_changed(|id| {
                if changes.contains_key(&id) {
                    Ok(())
                } else {
                    bad("missing changed node version")
                }
            })?;
        }
        if let Some(p) = old {
            for (i, old) in &p.rows {
                let at = p.index_after(*i);
                let Value::Array(row) = &rows[at] else {
                    return bad("expected an id/value pair");
                };
                if &rows[at] != old && !changes.contains_key(&read_id(&row[0])?) {
                    return bad("missing changed node version");
                }
            }
            // A node made (T-late) is a changed node, and so is a node gone.
            for (_, row) in &p.added {
                if !changes.contains_key(&read_id(&arr(row)?[0])?) {
                    return bad("missing changed node version");
                }
            }
            if gone.iter().any(|id| !changes.contains_key(id)) {
                return bad("missing changed node version");
            }
        }
        Ok((next_digest, changes, part, version))
    }

    /// The checks of a part's entries against the versions it moves between: its range, identity, entries and gaps,
    /// and its duplicates. The part.
    fn check_effects(
        &self,
        sp: &StreamPart,
        c: &BTreeMap<u64, Value>,
        old_version: u64,
        version: u64,
    ) -> R<Part> {
        let part = Part::read(&sp.part)?;
        if sp.from > sp.to
            || sp.first
                != part
                    .effects
                    .first()
                    .map_or(version, |e| e.envelope.sequence)
        {
            return bad("public part range/first");
        }
        if part.header != self.header.hash().to_bytes() || part.effects.len() as u64 != sp.entries {
            return bad("public part identity/count");
        }
        let mut cursor = old_version;
        let mut gaps = sp.gaps.iter();
        let mut gap = gaps.next();
        for e in &part.effects {
            if !public(e.envelope.audience) {
                return bad("private effect");
            };
            if e.envelope.sequence != cursor {
                let Some((first, count)) = gap else {
                    return bad("undeclared gap");
                };
                if *first != cursor || cursor.checked_add(*count) != Some(e.envelope.sequence) {
                    return bad("gap mismatch");
                };
                cursor = e.envelope.sequence;
                gap = gaps.next();
            }
            cursor = cursor.checked_add(1).ok_or_else(|| Refusal {
                name: "public-stream-record",
                detail: "sequence overflow".into(),
            })?;
        }
        if cursor != version {
            let Some((first, count)) = gap else {
                return bad("missing terminal gap");
            };
            if *first != cursor || cursor.checked_add(*count) != Some(version) {
                return bad("terminal gap mismatch");
            };
            gap = gaps.next();
        }
        if gap.is_some() || version < old_version {
            return bad("unmet gaps");
        }
        let mut duplicates = BTreeSet::new();
        for row in arr(field(c, 7)?)? {
            let row = arr(row)?;
            if row.len() != 2 {
                return bad("duplicate context shape");
            };
            let seq = uint(&row[0])?;
            let id = read_id(&row[1])?;
            if !duplicates.insert(seq)||!part.effects.iter().any(|e|e.envelope.sequence==seq&&matches!(&e.body,Body::Transfer(TransferRec::Arrive{transfer,..}) if *transfer==id)){return bad("duplicate context has no public arrival")}
        }
        Ok(part)
    }

    /// A checked part played: its versions, samples and events kept, the cursor moved on.
    fn finish(
        &mut self,
        sp: StreamPart,
        part: Part,
        changes: BTreeMap<Id, u64>,
        record: u64,
        version: u64,
    ) -> R<Played> {
        self.changed.extend(changes);
        let effects = part.effects;
        self.samples = effects
            .iter()
            .flat_map(|e| match &e.body {
                Body::Changes(cs) => cs
                    .iter()
                    .filter_map(|c| {
                        if let Change::Motion(h) = &c.change {
                            Some(*h)
                        } else {
                            None
                        }
                    })
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        self.events = effects
            .iter()
            .flat_map(|e| {
                e.events.iter().flatten().map(|ev| {
                    Value::Map(BTreeMap::from([
                        (1, Value::Text(ev.name.clone())),
                        (2, Value::Map(ev.fields.clone())),
                        (3, e.envelope.node.to_value()),
                        (4, int(e.envelope.at)),
                        (5, Value::Uint(e.envelope.sequence)),
                    ]))
                })
            })
            .collect();
        self.record = record;
        self.next += 1;
        Ok(Played {
            number: sp.number,
            from: sp.from,
            to: sp.to,
            entries: sp.entries,
            version,
            hash: Some(true),
        })
    }
    /// A live node's row value, found by its id in the state's node rows (#3799): no copy of the others.
    fn node_row(&self, id: Id) -> R<Option<&Value>> {
        let rows = arr(field(map(&self.state)?, 2)?)?;
        match row_index(rows, id)? {
            Some(i) => {
                let row = arr(&rows[i])?;
                if row.len() != 2 {
                    return bad("expected an id/value pair");
                }
                Ok(Some(&row[1]))
            }
            None => Ok(None),
        }
    }
    fn node_value(&self, id: Id) -> R<Value> {
        let Some(v) = self.node_row(id)? else {
            return refuse("node-missing", "not a public live node");
        };
        let n = NodeState::read(v)?;
        if self.incident.borrow().is_none() {
            let mut by: BTreeMap<Id, Vec<Value>> = BTreeMap::new();
            for row in arr(field(map(&self.state)?, 3)?)? {
                let row = arr(row)?;
                if row.len() != 2 {
                    return bad("expected an id/value pair");
                }
                let Ok(l) = LinkState::read(&row[1]) else {
                    continue;
                };
                let lid = read_id(&row[0])?;
                // As a node's query lists them: once for each end it is, its other end beside it (a link to
                // itself once).
                for (end, other) in [(l.ends[0], l.ends[1]), (l.ends[1], l.ends[0])] {
                    if end == other
                        && end == l.ends[1]
                        && by.get(&end).is_some_and(|r| {
                            r.last().is_some_and(
                                |x| matches!(x, Value::Array(a) if a[0] == lid.to_value()),
                            )
                        })
                    {
                        continue;
                    }
                    by.entry(end).or_default().push(Value::Array(vec![
                        lid.to_value(),
                        Value::Text(l.ty.clone()),
                        other.to_value(),
                        crate::hash::audience(l.audience),
                    ]));
                }
            }
            self.incident.replace(Some(by));
        }
        let rows = self
            .incident
            .borrow()
            .as_ref()
            .and_then(|by| by.get(&id).cloned())
            .unwrap_or_default();
        self.node_value_with_rows(id, n, rows)
    }
    fn node_value_with_rows(&self, id: Id, n: NodeState, rows: Vec<Value>) -> R<Value> {
        let mut m = BTreeMap::from([
            (1, id.to_value()),
            (2, Value::Text(n.kind)),
            (5, crate::hash::audience(n.audience)),
            (6, Value::Map(std::sync::Arc::unwrap_or_clone(n.fields))),
            (10, Value::Uint(self.changed.get(&id).copied().unwrap_or(0))),
        ]);
        m.extend(n.parent.map(|p| (3, p.to_value())));
        m.extend(n.slot.map(|s| (4, Value::Uint(s))));
        m.extend(n.place.map(|p| (7, p)));
        m.extend(n.motion.map(|p| (8, p)));
        m.insert(9, Value::Array(rows));
        Ok(Value::Map(m))
    }
    pub fn snapshot(&self) -> R<Vec<u8>> {
        let nodes = pairs(field(map(&self.state)?, 2)?)?;
        let links = pairs(field(map(&self.state)?, 3)?)?;
        let mut incident: BTreeMap<Id, Vec<Value>> = BTreeMap::new();
        for (lid, value) in links {
            let Ok(link) = LinkState::read(&value) else {
                continue;
            };
            for (index, id) in link.ends.iter().enumerate() {
                if index == 1 && link.ends[0] == link.ends[1] {
                    continue;
                }
                incident.entry(*id).or_default().push(Value::Array(vec![
                    lid.to_value(),
                    Value::Text(link.ty.clone()),
                    link.ends[1 - index].to_value(),
                    crate::hash::audience(link.audience),
                ]));
            }
        }
        encoded(&Value::Array(
            nodes
                .iter()
                .map(|(id, value)| {
                    self.node_value_with_rows(
                        *id,
                        NodeState::read(value)?,
                        incident.remove(id).unwrap_or_default(),
                    )
                })
                .collect::<R<Vec<_>>>()?,
        ))
    }
    pub fn query(&self, query: &[u8]) -> R<Vec<u8>> {
        let q = read_map(query, "public query")?;
        let which = uint(field(&q, 1)?)?;
        let arg = field(&q, 2)?;
        let out = match which {
            1 => self.node_value(read_id(arg)?)?,
            2 => {
                let id = read_id(arg)?;
                if self.node_row(id)?.is_none() {
                    return refuse("node-missing", "public parent absent");
                };
                let kind = match q.get(&3) {
                    Some(Value::Text(s)) => Some(s.as_str()),
                    None => None,
                    _ => return bad("query kind"),
                };
                let mut out = Vec::new();
                for row in arr(field(map(&self.state)?, 2)?)? {
                    let row = arr(row)?;
                    if row.len() != 2 {
                        return bad("expected an id/value pair");
                    }
                    let (i, n) = (read_id(&row[0])?, NodeState::read(&row[1])?);
                    if n.parent == Some(id)
                        && kind.is_none_or(|k| {
                            n.kind.as_str() == k
                                || n.kind.as_str().split_once('@').is_some_and(|(p, _)| p == k)
                        })
                    {
                        out.push(i.to_value())
                    }
                }
                Value::Array(out)
            }
            3 => {
                let id = read_id(arg)?;
                let mut out = Vec::new();
                for row in arr(field(map(&self.state)?, 3)?)? {
                    let row = arr(row)?;
                    if row.len() != 2 {
                        return bad("expected an id/value pair");
                    }
                    let (i, l) = (read_id(&row[0])?, LinkState::read(&row[1])?);
                    if l.ends.contains(&id) {
                        out.push(Value::Array(vec![
                            i.to_value(),
                            Value::Text(l.ty),
                            Value::Array(l.ends.iter().map(|i| i.to_value()).collect()),
                            Value::Uint(u64::from(l.owner == End::Second)),
                            crate::hash::audience(l.audience),
                        ]))
                    }
                }
                Value::Array(out)
            }
            4 => {
                let mut id = read_id(arg)?;
                if self.node_row(id)?.is_none() {
                    return refuse("node-missing", "not a public live node");
                };
                let mut out = Vec::new();
                loop {
                    let Some(v) = self.node_row(id)? else {
                        return refuse("frame-unavailable", "public path crosses an opaque frame");
                    };
                    out.push(id.to_value());
                    let n = NodeState::read(v)?;
                    if let Some(p) = n.parent {
                        id = p
                    } else {
                        break;
                    }
                }
                Value::Array(out)
            }
            5 => {
                let since = uint(arg)?;
                let mut out = self
                    .changed
                    .iter()
                    .filter(|(_, v)| **v > since)
                    .map(|(i, v)| (*v, *i))
                    .collect::<Vec<_>>();
                out.sort();
                Value::Array(
                    out.into_iter()
                        .map(|(v, i)| Value::Array(vec![i.to_value(), Value::Uint(v)]))
                        .collect(),
                )
            }
            6 => {
                let id = read_id(arg)?;
                let Value::Map(mut n) = self.node_value(id)? else {
                    unreachable!()
                };
                n.remove(&10);
                Value::Bytes(Hash::of(Purpose::StatePublic, &encoded(&Value::Map(n))?).to_bytes())
            }
            // Several nodes at once (the page's reader after a part, #4684): `[id, ...]` → the record of each that is a
            // live public node, as query 1 answers it, in the order asked; one not here is left out. Its cost follows
            // the ids asked, not the world (query 1's row search and link index), unlike a whole snapshot.
            7 => {
                let mut out = Vec::new();
                for id in arr(arg)? {
                    let id = read_id(id)?;
                    if self.node_row(id)?.is_some() {
                        out.push(self.node_value(id)?);
                    }
                }
                Value::Array(out)
            }
            _ => return bad("query is 1 through 7"),
        };
        encoded(&out)
    }
}

#[cfg(test)]
mod i4192_frame_tests;

#[cfg(test)]
mod w16_snapshot_tests;

#[cfg(test)]
mod gone_in_place_tests;

#[cfg(test)]
mod deferred_effect_tests;

#[cfg(test)]
mod m22_projection_tests;

#[cfg(test)]
mod field_rows_tests;

#[cfg(test)]
mod aloft_rows_tests;

#[cfg(test)]
mod bucketed_digest_tests;
