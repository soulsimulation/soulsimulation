//! The archive packed and shipped, and history bundles made from it (Engine v2 V3, #2712; contract T7). The log is
//! what is kept for ever; everything here but the archive objects is a view that can be made again from them. The
//! object layout and the write sum are in `v2/docs/archive.md`.
//!
//! 1. **A packer off the clock thread** ([`Archiver::spawn`]) is handed each record once it is durable (K4), as R3's
//!    tier is, and packs records into **archive objects**: deflate of `{1: format, 2: T6 header bytes, 3: first
//!    record, 4: [record, ...]}`, then the CRC-32C of the compressed bytes, little-endian. An object closes at
//!    [`TARGET`] bytes of records, when a record falls in a new world day, or at shutdown. Objects are written once
//!    (create only) and never changed.
//! 2. **A manifest per world day** names that day's objects with their SHA-256 and the previous day's manifest; a
//!    **head** names the world's root and its kind (where replay starts) and the newest manifest. A manifest is
//!    rewritten as its day gains objects; the head only when a new day begins.
//! 3. **Bundles** ([`Bundler`], formats in `replica::history`) are the public view at the history level, one
//!    minute of world time each, with a public snapshot at each start, and a **day index** per day, written when the
//!    day closes and at shutdown, and the next day's, empty, written ahead with it, so the day after a day with a
//!    bundle has an index from its first minute. A window with no public record writes no bundle: **a still world
//!    writes nothing** more, and a day after a still day has no index until its first bundle ([`seek`] walks back
//!    over it).
//!    A bundle is stored deflated ([`bundle_stored`], #3284); its day index names the SHA-256 of its bytes before.
//!    A large ground is not in it: it names the ground's files, stored once each, before it (#10197).
//!    A world given a limit keeps the first minute of each of its oldest hours ([`Shelf::thin`], #10378).
//! 4. **No words** (T8): records hold text by reference, and so do objects and bundles; [`words`] scans for them.
//! 5. **Restore** ([`fetch`], [`restore`]) reads the head, the manifests and the objects, checks each against its
//!    hash and checksum, and replays the records from the root with K5's [`replay`]: no local file is read.
//!
//! The store is W8's: an S3-compatible bucket (R2) over HTTP, or its in-memory stand-in. Never production's bucket
//! from a test. Not here: ten-second shipping (O3), serving a restored world (O12), seeking (V4), removal (W7).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use directoryd::directory::store::{Store, Tag, When};
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use replica::audience::{REFERENCE, WORDS};
use replica::effects::{Effect, Header, Part, Refusal, State, read_id};
use replica::encode::{Name, Value, decode, encode, encoded_len};
use replica::history::events::{ClosedKinds, HOUR, Indexer, KeptFields, PUBLIC, YEAR_DAYS};
use replica::history::shown::Shown;
use replica::history::{Bundle, DAY, DayIndex, WINDOW_LEAST, day_of, public_snapshot};
use replica::ids::{Hash, Id, Sha256, sha256};
use replica::kinds::defined::defines;
use replica::stream::far::File;
use replica::stream::named::Named;
use replica::stream::public::{Projection, project, touched};
use replica::time::{Line, TimeEffect};
use replica::tree::{Tree, marked};
use replica::views::{Key, Level, Redactions, View};
use replica::world_model::Audience;
use sim::checkpoint::replay;
use sim::log::crc32c;

pub mod changes;
pub mod live;
pub mod past;
pub mod script;
pub mod thin;

pub type R<T> = Result<T, Refusal>;

pub fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// The S3-compatible store named by `ARCHIVE_STORE_ENDPOINT`, `_BUCKET`, `_REGION` (default `auto`),
/// `_ACCESS_KEY_ID`, `_SECRET_ACCESS_KEY` and `_PREFIX`: a local stand-in or a scratch bucket, never production's.
pub fn store() -> R<directoryd::directory::s3::S3> {
    let var = |k: &str| std::env::var(format!("ARCHIVE_STORE_{k}")).unwrap_or_default();
    if var("ENDPOINT").is_empty() {
        return refuse("store-settings", "ARCHIVE_STORE_ENDPOINT is not set");
    }
    let region = Some(var("REGION")).filter(|r| !r.is_empty());
    directoryd::directory::s3::S3::new(
        &var("ENDPOINT"),
        &var("BUCKET"),
        region.as_deref().unwrap_or("auto"),
        &var("ACCESS_KEY_ID"),
        &var("SECRET_ACCESS_KEY"),
        &var("PREFIX"),
    )
}

fn enc(v: &Value) -> R<Vec<u8>> {
    encode(v).or_else(|e| refuse("encoding", e.to_string()))
}

fn dec(bytes: &[u8]) -> R<Value> {
    decode(bytes)
        .map(|d| d.value)
        .or_else(|e| refuse("encoding", e.to_string()))
}

fn map(pairs: Vec<(u64, Value)>) -> Value {
    Value::Map(pairs.into_iter().collect())
}

fn text(s: &str) -> Value {
    Value::Bytes(s.as_bytes().to_vec())
}

fn read_text(v: Option<&Value>, what: &str) -> R<String> {
    match v {
        Some(Value::Bytes(b)) => {
            String::from_utf8(b.clone()).or_else(|_| refuse("archive-bad", what.to_owned()))
        }
        _ => refuse("archive-bad", format!("{what} is missing")),
    }
}

fn read_u64(v: Option<&Value>, what: &str) -> R<u64> {
    match v {
        Some(Value::Uint(u)) => Ok(*u),
        _ => refuse("archive-bad", format!("{what} is not a count")),
    }
}

/// The archive format this build writes and reads: objects, manifests and the head.
pub const FORMAT: u64 = 1;

/// An object closes once it holds this many bytes of records (64 MiB; some minutes of a busy world's log).
pub const TARGET: usize = 64 << 20;

/// The most bytes an object may inflate to: twice the target, as one record past it may be large.
const INFLATE_MOST: usize = 2 * TARGET + (16 << 20);

/// An archive object as read (rule 1): the header its records name, its first record's number and the records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub header: Vec<u8>,
    pub first: u64,
    pub records: Vec<Vec<u8>>,
}

impl Segment {
    /// Its stored bytes: deflate of the CBOR body, then that's CRC-32C.
    pub fn to_bytes(&self) -> R<Vec<u8>> {
        let body = enc(&map(vec![
            (1, Value::Uint(FORMAT)),
            (2, Value::Bytes(self.header.clone())),
            (3, Value::Uint(self.first)),
            (
                4,
                Value::Array(self.records.iter().cloned().map(Value::Bytes).collect()),
            ),
        ]))?;
        let mut out = compress_to_vec(&body, 6);
        out.extend_from_slice(&crc32c(0, &out).to_le_bytes());
        Ok(out)
    }

    /// The body an object's bytes hold, checked by its CRC-32C and inflated.
    pub fn body(bytes: &[u8]) -> R<Vec<u8>> {
        if bytes.len() < 4 {
            return refuse("archive-crc", "shorter than its checksum");
        }
        let (z, sum) = bytes.split_at(bytes.len() - 4);
        if crc32c(0, z).to_le_bytes() != sum {
            return refuse("archive-crc", "the checksum does not match the bytes");
        }
        decompress_to_vec_with_limit(z, INFLATE_MOST)
            .or_else(|e| refuse("archive-inflate", format!("{:?}", e.status)))
    }

    pub fn read(bytes: &[u8]) -> R<Segment> {
        let Value::Map(mut m) = dec(&Segment::body(bytes)?)? else {
            return refuse("archive-bad", "an object is a map");
        };
        if m.get(&1) != Some(&Value::Uint(FORMAT)) {
            return refuse("archive-format", "an object of another format");
        }
        let (Some(Value::Bytes(header)), Some(Value::Uint(first)), Some(Value::Array(recs))) =
            (m.remove(&2), m.remove(&3), m.remove(&4))
        else {
            return refuse(
                "archive-bad",
                "an object is {1, 2: header, 3: first, 4: records}",
            );
        };
        let records = recs
            .into_iter()
            .map(|r| match r {
                Value::Bytes(b) => Ok(b),
                _ => refuse("archive-bad", "a record is bytes"),
            })
            .collect::<R<_>>()?;
        Ok(Segment {
            header,
            first,
            records,
        })
    }
}

/// Object writes a world made, by what they were (`v2/docs/archive.md`, the write sum).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Writes {
    pub objects: u64,
    pub manifests: u64,
    pub heads: u64,
    pub bundles: u64,
    pub indexes: u64,
    /// The event index's hours and the coarse levels (V4).
    pub views: u64,
}

impl Writes {
    pub fn total(&self) -> u64 {
        self.objects + self.manifests + self.heads + self.bundles + self.indexes + self.views
    }

    fn add(&mut self, o: Writes) {
        self.objects += o.objects;
        self.manifests += o.manifests;
        self.heads += o.heads;
        self.bundles += o.bundles;
        self.indexes += o.indexes;
        self.views += o.views;
    }
}

/// One store shared by the packer and the shelf, on the archiver's thread.
pub struct Shared<S>(pub std::sync::Arc<S>);

impl<S> Clone for Shared<S> {
    fn clone(&self) -> Self {
        Shared(self.0.clone())
    }
}

impl<S: Store> Store for Shared<S> {
    fn get(&self, key: &str) -> R<Option<directoryd::directory::store::Object>> {
        self.0.get(key)
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.0.put(key, bytes, when)
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.0.list(prefix)
    }

    fn listed(&self, prefix: &str) -> R<Vec<(String, Tag)>> {
        self.0.listed(prefix)
    }

    fn delete(&self, key: &str) -> R<()> {
        self.0.delete(key)
    }
}

/// Writes `bytes` at `key`: create only when `etag` is none, else only over that version. Returns the new ETag.
fn put<S: Store>(store: &S, key: &str, bytes: &[u8], etag: Option<&str>) -> R<String> {
    store.put(key, bytes, etag.map_or(When::Absent, When::Is))
}

/// The last entry's world time, when the record has an entry. Empty parts carry no observation time.
fn record_at(bytes: &[u8]) -> R<Option<i64>> {
    Ok(Part::read(bytes)?.effects.last().map(|e| e.envelope.at))
}

/// One row of a day's manifest: an object's key, its epoch, first record, record count and SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub epoch: u64,
    pub first: u64,
    pub count: u64,
    pub sha256: [u8; 32],
}

/// A day's manifest (rule 2): `{1: format, 2: day, 3: [[key, epoch, first, count, SHA-256], ...], 4: previous}`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub day: i64,
    pub rows: Vec<Row>,
    pub previous: Option<String>,
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

impl Manifest {
    pub fn to_bytes(&self) -> R<Vec<u8>> {
        let rows = self
            .rows
            .iter()
            .map(|r| {
                Value::Array(vec![
                    text(&r.key),
                    Value::Uint(r.epoch),
                    Value::Uint(r.first),
                    Value::Uint(r.count),
                    Value::Bytes(r.sha256.to_vec()),
                ])
            })
            .collect();
        let mut m = vec![
            (1, Value::Uint(FORMAT)),
            (2, int(self.day)),
            (3, Value::Array(rows)),
        ];
        m.extend(self.previous.as_deref().map(|p| (4, text(p))));
        enc(&map(m))
    }

    pub fn read(bytes: &[u8]) -> R<Manifest> {
        let Value::Map(m) = dec(bytes)? else {
            return refuse("archive-bad", "a manifest is a map");
        };
        let day = match m.get(&2) {
            Some(Value::Uint(u)) => *u as i64,
            Some(Value::Nint(n)) => -1 - *n as i64,
            _ => return refuse("archive-bad", "a manifest's day"),
        };
        let Some(Value::Array(rows)) = m.get(&3) else {
            return refuse("archive-bad", "a manifest's rows");
        };
        let rows = rows
            .iter()
            .map(|r| match r {
                Value::Array(p) if p.len() == 5 => Ok(Row {
                    key: read_text(p.first(), "a key")?,
                    epoch: read_u64(p.get(1), "an epoch")?,
                    first: read_u64(p.get(2), "a first record")?,
                    count: read_u64(p.get(3), "a count")?,
                    sha256: match &p[4] {
                        Value::Bytes(b) => b
                            .as_slice()
                            .try_into()
                            .or_else(|_| refuse("archive-bad", "a SHA-256"))?,
                        _ => return refuse("archive-bad", "a SHA-256"),
                    },
                }),
                _ => refuse("archive-bad", "a manifest row"),
            })
            .collect::<R<_>>()?;
        let previous = m
            .get(&4)
            .map(|p| read_text(Some(p), "a previous manifest"))
            .transpose()?;
        Ok(Manifest {
            day,
            rows,
            previous,
        })
    }
}

/// The head (rule 2): `{1: format, 2: root id, 3: root kind, 4: newest manifest}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub root: Id,
    pub kind: Name,
    pub newest: String,
    pub base: Option<[u8; 32]>,
}

impl Head {
    pub fn to_bytes(&self) -> R<Vec<u8>> {
        let mut fields = vec![
            (1, Value::Uint(FORMAT)),
            (2, self.root.to_value()),
            (3, Value::Text(self.kind.clone())),
            (4, text(&self.newest)),
        ];
        fields.extend(self.base.map(|b| (5, Value::Bytes(b.to_vec()))));
        enc(&map(fields))
    }

    pub fn read(bytes: &[u8]) -> R<Head> {
        let Value::Map(m) = dec(bytes)? else {
            return refuse("archive-bad", "a head is a map");
        };
        let (Some(root), Some(Value::Text(kind))) = (m.get(&2), m.get(&3)) else {
            return refuse("archive-bad", "a head is {2: root, 3: kind, 4: newest}");
        };
        Ok(Head {
            root: read_id(root)?,
            kind: kind.clone(),
            newest: read_text(m.get(&4), "the newest manifest")?,
            base: m
                .get(&5)
                .map(|v| match v {
                    Value::Bytes(b) => b
                        .as_slice()
                        .try_into()
                        .or_else(|_| refuse("archive-base", "base digest")),
                    _ => refuse("archive-base", "base digest"),
                })
                .transpose()?,
        })
    }
}

/// Exact trusted K5/header recovery source; private and immutable, never a public bundle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    pub header: Vec<u8>,
    pub checkpoint: Vec<u8>,
    pub record: u64,
}
impl Base {
    pub fn read(header: &[u8], checkpoint: &[u8]) -> R<Self> {
        let h = Header::read(header)?;
        let restored = sim::checkpoint::read_bytes(checkpoint)?;
        let root = restored
            .tree
            .node(restored.tree.root())
            .ok_or_else(|| Refusal {
                name: "archive-base",
                detail: "checkpoint root missing".into(),
            })?;
        if restored.root.version.lineage != h.lineage
            || restored.root.version.zone != h.zone
            || restored.root.version.epoch != h.epoch
            || restored.root.version.sequence != restored.tree.next()
            || root.id() != h.zone
            || !h.kinds.contains(root.kind())
        {
            return refuse(
                "archive-base-mismatch",
                "checkpoint identity/version/root pin",
            );
        }
        Ok(Self {
            header: header.to_vec(),
            checkpoint: checkpoint.to_vec(),
            record: restored.root.record,
        })
    }
    /// First publication of a filtered fork uses its original sealed record-zero base. Engine recovery still
    /// uses its newest checkpoint; both routes must reach exactly the same canonical state and durable boundary.
    pub fn initial_fork(
        header: &[u8],
        original: &[u8],
        newest: &[u8],
        found: &sim::log::Recovered,
    ) -> R<Self> {
        let base = Self::read(header, original)?;
        let latest = Self::read(header, newest)?;
        let h = Header::read(header)?;
        let initial = sim::checkpoint::read_bytes(original)?;
        let log = found.header.as_ref().ok_or_else(|| Refusal {
            name: "archive-source-missing",
            detail: "fork log header".into(),
        })?;
        if base.record != 0
            || found.first != 0
            || log.epoch != h.epoch
            || initial.root.log
                != Some(sim::log::At {
                    record: 0,
                    offset: sim::log::HEADER_LEN as u64,
                    crc: log.salt,
                })
            || latest.record > found.records.len() as u64
        {
            return refuse(
                "archive-source-missing",
                "original fork boundary or contiguous source",
            );
        }
        // Every kind is one the header pins, or one the world defines itself: as each reader of a world asks (#9805).
        let check_pins = |tree: &Tree| -> R<()> {
            let state = tree.to_state();
            let unpinned: BTreeSet<&Name> = state
                .nodes
                .values()
                .chain(state.in_flight.values().flat_map(|f| f.nodes.values()))
                .map(|n| &n.kind)
                .filter(|k| !h.kinds.contains(k))
                .collect();
            if unpinned.iter().any(|k| !defines(tree, k)) {
                return refuse(
                    "archive-base-mismatch",
                    "checkpoint definition pin absent from exact header",
                );
            }
            Ok(())
        };
        let mut from_original = base.tree()?;
        let mut from_latest = latest.tree()?;
        check_pins(&from_original)?;
        check_pins(&from_latest)?;
        for (record, bytes) in found.records.iter().enumerate() {
            if record as u64 == latest.record
                && state_hash(&mut from_original)? != state_hash(&mut from_latest)?
            {
                return refuse(
                    "archive-source-mismatch",
                    "original replay differs from newest checkpoint",
                );
            }
            if sim::recorder::is_input(bytes) {
                sim::recorder::read(bytes)?;
            } else {
                let part = Part::read(bytes)?;
                from_original.apply(&h, &part)?;
                if record as u64 >= latest.record {
                    from_latest.apply(&h, &part)?;
                }
            }
        }
        if state_hash(&mut from_original)? != state_hash(&mut from_latest)? {
            return refuse(
                "archive-source-mismatch",
                "original and newest final replay differ",
            );
        }
        Ok(base)
    }
    pub fn tree(&self) -> R<Tree> {
        Ok(sim::checkpoint::read_bytes(&self.checkpoint)?.tree)
    }
    pub fn bytes(&self) -> R<Vec<u8>> {
        enc(&map(vec![
            (1, Value::Uint(1)),
            (2, Value::Bytes(self.header.clone())),
            (3, Value::Bytes(self.checkpoint.clone())),
        ]))
    }
    fn stored(bytes: &[u8]) -> R<Self> {
        let Value::Map(m) = dec(bytes)? else {
            return refuse("archive-base", "base map");
        };
        let (Some(Value::Uint(1)), Some(Value::Bytes(h)), Some(Value::Bytes(c))) =
            (m.get(&1), m.get(&2), m.get(&3))
        else {
            return refuse("archive-base", "base fields");
        };
        Self::read(h, c)
    }
}

// --- The packer ---------------------------------------------------------------------------------------------------

/// Packs durable records into archive objects and keeps the manifests and the head (rules 1 and 2).
pub struct Packer<S: Store> {
    store: S,
    prefix: String,
    target: usize,
    header: Vec<u8>,
    epoch: u64,
    root: Id,
    kind: Name,
    open: Vec<Vec<u8>>,
    open_first: u64,
    open_bytes: usize,
    open_day: i64,
    next: u64,
    day: Option<(Manifest, Option<String>)>,
    head_etag: Option<String>,
    base: Option<[u8; 32]>,
    pub writes: Writes,
    /// For [`Packer::took`]: the manifests' rows, and the last closed object read (its first record, its records), kept
    /// while records already taken are sent again.
    rows: Option<Vec<Row>>,
    read: Option<(u64, Vec<Vec<u8>>)>,
}

impl<S: Store> Packer<S> {
    /// A packer for the world whose root is `root` (of `kind`), its log's records named by `header` (T6's stored
    /// bytes), writing keys under `prefix`. A world already archived resumes after its newest object of this epoch.
    pub fn open(store: S, prefix: &str, header: &[u8], root: Id, kind: Name) -> R<Packer<S>> {
        let epoch = Header::read(header)?.epoch;
        let mut p = Packer {
            store,
            prefix: prefix.to_owned(),
            target: TARGET,
            header: header.to_vec(),
            epoch,
            root,
            kind,
            open: Vec::new(),
            open_first: 0,
            open_bytes: 0,
            open_day: 0,
            next: 0,
            day: None,
            head_etag: None,
            base: None,
            writes: Writes::default(),
            rows: None,
            read: None,
        };
        if let Some(h) = p.store.get(&p.key("head"))? {
            p.head_etag = Some(h.etag);
            let head = Head::read(&h.bytes)?;
            if head.base.is_some() {
                return refuse("archive-based-head", "use the based archive reader");
            }
            let newest = head.newest;
            let Some(m) = p.store.get(&newest)? else {
                return refuse("archive-missing", newest);
            };
            let manifest = Manifest::read(&m.bytes)?;
            p.open_day = manifest.day;
            if let Some(r) = manifest.rows.iter().rev().find(|r| r.epoch == epoch) {
                p.next = r.first + r.count;
            }
            p.day = Some((manifest, Some(m.etag)));
        }
        p.open_first = p.next;
        Ok(p)
    }

    /// A packer for a based archive, from `base` or after the newest object its head reaches.
    pub fn open_based(store: S, prefix: &str, base: &Base) -> R<Self> {
        let header = Header::read(&base.header)?;
        let tree = base.tree()?;
        let root = tree.node(tree.root()).ok_or_else(|| Refusal {
            name: "archive-base",
            detail: "root missing".into(),
        })?;
        let bytes = base.bytes()?;
        let hash = sha256(&bytes);
        let mut p = Self {
            store,
            prefix: prefix.into(),
            target: TARGET,
            header: base.header.clone(),
            epoch: header.epoch,
            root: root.id(),
            kind: root.kind().clone(),
            open: Vec::new(),
            open_first: base.record,
            open_bytes: 0,
            open_day: 0,
            next: base.record,
            day: None,
            head_etag: None,
            base: Some(hash),
            writes: Writes::default(),
            rows: None,
            read: None,
        };
        let key = p.key(&format!("base/{}", replica::encode::to_hex(&hash)));
        immutable_store(&p.store, &key, &bytes)?;
        if let Some(old) = p.store.get(&p.key("head"))? {
            let h = Head::read(&old.bytes)?;
            if h.base != Some(hash) || h.root != p.root || h.kind != p.kind {
                return refuse("archive-base-mismatch", "durable archive base differs");
            }
            p.head_etag = Some(old.etag);
            if !h.newest.is_empty() {
                let m = get(&p.store, &h.newest)?;
                let m = Manifest::read(&m)?;
                let row = m.rows.last().ok_or_else(|| Refusal {
                    name: "archive-gap",
                    detail: "empty based range".into(),
                })?;
                p.next = row.first.checked_add(row.count).ok_or_else(|| Refusal {
                    name: "archive-gap",
                    detail: "range overflow".into(),
                })?;
                p.open_day = m.day;
                p.day = Some((m, Some(h.newest)));
            }
        } else {
            let h = Head {
                root: p.root,
                kind: p.kind.clone(),
                newest: String::new(),
                base: Some(hash),
            };
            p.head_etag = Some(p.store.put(&p.key("head"), &h.to_bytes()?, When::Absent)?);
            p.writes.heads += 1;
        }
        p.open_first = p.next;
        Ok(p)
    }

    /// The bytes of records an object closes at (a test sets it small).
    pub fn set_target(&mut self, bytes: usize) {
        self.target = bytes.max(1);
    }

    fn key(&self, rest: &str) -> String {
        format!("{}archive/{rest}", self.prefix)
    }

    /// Takes record `n` of the log, once durable. A record already archived is passed over; a gap is refused.
    pub fn push(&mut self, n: u64, bytes: Vec<u8>) -> R<()> {
        if n < self.next {
            return Ok(());
        }
        if n > self.next {
            return refuse("archive-gap", format!("record {n} after {}", self.next));
        }
        (self.rows, self.read) = (None, None);
        let day = if self.base.is_some() && sim::recorder::is_input(&bytes) {
            sim::recorder::read(&bytes)?;
            self.open_day
        } else {
            record_at(&bytes)?.map_or(self.open_day, day_of)
        };
        if !self.open.is_empty() && day != self.open_day {
            self.close()?;
        }
        self.open_day = day;
        self.open_bytes += bytes.len();
        self.open.push(bytes);
        self.next += 1;
        if self.open_bytes >= self.target {
            self.close()?;
        }
        Ok(())
    }

    /// Whether the archive took record `n` as `bytes` (M20, #5554): from the open object, or from the closed one
    /// that holds it, read back from the store and checked against its manifest. A start sends again the records
    /// since the log's last cut, in order, so the manifests' rows from there on are read once and the last object read
    /// is kept, until the last closed record is sent again or a new one comes.
    fn took(&mut self, n: u64, bytes: &[u8]) -> R<bool> {
        if n >= self.next {
            return Ok(false);
        }
        if n >= self.open_first {
            return Ok(self
                .open
                .get((n - self.open_first) as usize)
                .map(Vec::as_slice)
                == Some(bytes));
        }
        if !self
            .read
            .as_ref()
            .is_some_and(|(first, records)| n >= *first && n - first < records.len() as u64)
        {
            let covers = |rows: &Vec<Row>| rows.last().is_some_and(|r| r.first <= n);
            if !self.rows.as_ref().is_some_and(covers) {
                self.rows = Some(self.closed_rows(n)?);
            }
            let Some(r) = self
                .rows
                .iter()
                .flatten()
                .find(|r| r.first <= n && n - r.first < r.count)
            else {
                return Ok(false);
            };
            // The object read before goes first: two are never held at once.
            self.read = None;
            let object = get(&self.store, &r.key)?;
            if sha256(&object) != r.sha256 {
                return refuse("archive-hash", r.key.clone());
            }
            let s = Segment::read(&object)?;
            self.read = Some((s.first, s.records));
        }
        let same = self.read.as_ref().is_some_and(|(first, records)| {
            n.checked_sub(*first)
                .and_then(|i| records.get(i as usize))
                .map(Vec::as_slice)
                == Some(bytes)
        });
        if n + 1 == self.open_first {
            (self.rows, self.read) = (None, None);
        }
        Ok(same)
    }

    /// The row of each closed object of this epoch from the one that holds record `from` on, read from the newest
    /// manifest back: newest first.
    fn closed_rows(&self, from: u64) -> R<Vec<Row>> {
        let mut rows: Vec<Row> = Vec::new();
        let mut manifest = self.day.as_ref().map(|(m, _)| m.clone());
        while let Some(m) = manifest {
            let own = m.rows.into_iter().rev().filter(|r| r.epoch == self.epoch);
            rows.extend(own);
            if rows.last().is_some_and(|r| r.first <= from) {
                break;
            }
            manifest = match &m.previous {
                Some(key) => Some(Manifest::read(&get(&self.store, key)?)?),
                None => None,
            };
        }
        Ok(rows)
    }

    /// The records of the open object, kept in memory until it closes, and their bytes (#9795): under the target after
    /// every push, and none right after a close.
    pub fn open_records(&self) -> (u64, u64) {
        (self.open.len() as u64, self.open_bytes as u64)
    }

    /// Closes the open object, if any (at shutdown, or a test's end).
    pub fn flush(&mut self) -> R<()> {
        if self.open.is_empty() {
            return Ok(());
        }
        self.close()
    }

    fn close(&mut self) -> R<()> {
        // A closed object gains a manifest row: read the rows again when a record is next sent again.
        self.rows = None;
        let seg = Segment {
            header: self.header.clone(),
            first: self.open_first,
            records: std::mem::take(&mut self.open),
        };
        let bytes = seg.to_bytes()?;
        let key = if self.base.is_some() {
            self.key(&format!(
                "obj/{:010}-{:020}-{}",
                self.epoch,
                seg.first,
                replica::encode::to_hex(&sha256(&bytes))
            ))
        } else {
            self.key(&format!("obj/{:010}-{:020}", self.epoch, seg.first))
        };
        put(&self.store, &key, &bytes, None)?;
        self.writes.objects += 1;
        let row = Row {
            key,
            epoch: self.epoch,
            first: seg.first,
            count: seg.records.len() as u64,
            sha256: sha256(&bytes),
        };
        self.open_first = self.next;
        self.open_bytes = 0;
        if let Some(base) = self.base {
            let previous = self.day.as_ref().and_then(|(_, key)| key.clone());
            let manifest = Manifest {
                day: self.open_day,
                rows: vec![row],
                previous,
            };
            let key = self.key(&format!(
                "range/{:010}-{:020}-{}",
                self.epoch,
                seg.first,
                replica::encode::to_hex(&sha256(&bytes))
            ));
            immutable_store(&self.store, &key, &manifest.to_bytes()?)?;
            let head = Head {
                root: self.root,
                kind: self.kind.clone(),
                newest: key.clone(),
                base: Some(base),
            };
            self.head_etag = Some(put(
                &self.store,
                &self.key("head"),
                &head.to_bytes()?,
                self.head_etag.as_deref(),
            )?);
            self.day = Some((manifest, Some(key)));
            self.writes.manifests += 1;
            self.writes.heads += 1;
            return Ok(());
        }
        let new_day = match &self.day {
            Some((m, _)) => m.day != self.open_day,
            None => true,
        };
        if new_day {
            let previous = self
                .day
                .as_ref()
                .map(|(m, _)| self.key(&format!("day/{:08}", m.day)));
            let m = Manifest {
                day: self.open_day,
                rows: Vec::new(),
                previous,
            };
            self.day = Some((m, None));
        }
        let (m, etag) = self.day.as_mut().expect("a day is open");
        m.rows.push(row);
        let mkey = format!("{}archive/day/{:08}", self.prefix, m.day);
        *etag = Some(put(&self.store, &mkey, &m.to_bytes()?, etag.as_deref())?);
        self.writes.manifests += 1;
        if new_day {
            let head = Head {
                root: self.root,
                kind: self.kind.clone(),
                newest: mkey,
                base: None,
            };
            let hkey = self.key("head");
            self.head_etag = Some(put(
                &self.store,
                &hkey,
                &head.to_bytes()?,
                self.head_etag.as_deref(),
            )?);
            self.writes.heads += 1;
        }
        Ok(())
    }
}

// --- Bundles ------------------------------------------------------------------------------------------------------

/// How long a bundle's window is, µs: one minute (V4, #2713). A seek fetches a snapshot and one whole bundle, and at
/// the busiest load a five-minute bundle alone is past what the reference link carries in two seconds
/// (`v2/docs/archive.md`, seeking).
pub const WINDOW: i64 = WINDOW_LEAST;

/// Builds bundles from records (rule 3): the root's public view at the history level ([`Level::Sampled`]: motion
/// thinned to one sample a second per node, R3's lowest level that still draws motion), in windows of [`WINDOW`] of
/// world time, each with the public snapshot at its start.
struct BasedWindow {
    start: i64,
    snapshot: Value,
    view: View,
    baseline: Value,
    /// The digest of the projection last observed in the window (its last row's, or its baseline's).
    observed_digest: Vec<u8>,
    cursor: (u64, u64),
    rows: Vec<Value>,
    base_hash: [u8; 32],
}

/// The window a record of the window `start` goes into while `open` is the open one: never one before it. A minute, once
/// begun, is never opened again. A log may hold a record a tick older than the one before it (#10251); over a minute's
/// border it would close the new minute and open the old one with nothing but itself in it, in that one's place.
fn not_before(open: Option<i64>, start: i64) -> i64 {
    open.map_or(start, |open| start.max(open))
}

#[derive(Default)]
struct BasedHistory {
    anchor: Option<i64>,
    open: Option<BasedWindow>,
    base_hash: [u8; 32],
}

pub struct Bundler {
    header: Option<Header>,
    redactions: Redactions,
    /// The world before and after the effect being fed: as the public has it, with what is in a closed container left
    /// out, when `shown` follows the whole of it (#8861).
    before: State,
    after: State,
    shown: Option<Shown>,
    root: Id,
    /// The open window: where it starts, the public's copy there, which it shares with `before`, and what it gathered.
    open: Option<(i64, State, View)>,
    based: Option<BasedHistory>,
    /// `before`'s public projection, by rows (#5577); stale after an effect whose rows could not be told one by one.
    public: Option<Projection>,
    stale: bool,
    /// The large grounds, which the public's copy names in place of their tiles (#10197); none before the first entry, nor
    /// in a world that doesn't keep its tiles in blocks.
    grounds: Option<Named>,
    /// What the open window came to when it was last weighed, and the bytes it gathered since.
    weight: usize,
    /// The weight from which it is weighed again.
    weigh_at: usize,
    /// The window left out last: while it is open nothing of it is gathered.
    left_out: Option<i64>,
    /// The windows left out that [`Archiver::left_out`] has not given yet.
    unsaid: Vec<i64>,
}

impl Bundler {
    pub fn new(root: Id, kind: Name) -> Bundler {
        let s = State::start(root, kind);
        Bundler {
            header: None,
            redactions: Redactions::default(),
            before: s.clone(),
            after: s,
            shown: None,
            root,
            open: None,
            based: None,
            public: None,
            stale: false,
            grounds: None,
            weight: 0,
            weigh_at: BUNDLE_MOST,
            left_out: None,
            unsaid: Vec::new(),
        }
    }

    pub fn from_base(base: &Base) -> R<Self> {
        Self::from_base_with_redactions(base, Redactions::default())
    }
    pub fn from_base_with_redactions(base: &Base, redactions: Redactions) -> R<Self> {
        let tree = base.tree()?;
        let state = tree.to_state();
        Ok(Self {
            header: Some(Header::read(&base.header)?),
            redactions,
            before: state.clone(),
            after: state,
            shown: None,
            root: tree
                .node(tree.root())
                .ok_or_else(|| Refusal {
                    name: "archive-base",
                    detail: "root missing".into(),
                })?
                .id(),
            open: None,
            based: Some(BasedHistory {
                base_hash: sha256(&base.bytes()?),
                ..BasedHistory::default()
            }),
            public: None,
            stale: false,
            grounds: None,
            weight: 0,
            weigh_at: BUNDLE_MOST,
            left_out: None,
            unsaid: Vec::new(),
        })
    }
    /// A bundler not yet fed, to tell nothing of what is inside a thing of a `closed` kind (#8861).
    pub fn keeping(self, closed: ClosedKinds) -> Self {
        self.keeping_fields(closed, None)
    }
    /// [`Bundler::keeping`], to tell nothing either of the fields `kept` names, when given, nor then of the fields a kind
    /// a creator defined in the world keeps (`Shown::keeping`).
    pub fn keeping_fields(mut self, closed: ClosedKinds, kept: Option<KeptFields>) -> Self {
        if !closed.is_empty() || kept.is_some() {
            let (shown, public) = Shown::keeping(self.after, closed, kept);
            self.before = public.clone();
            self.after = public;
            self.shown = Some(shown);
        }
        self
    }

    /// The whole world as it stands after what was fed, what is in closed containers with it.
    fn world(&self) -> &State {
        self.shown.as_ref().map_or(&self.after, Shown::world)
    }

    /// The copies of the world share what `e`, applied to all of them, made.
    fn share(&mut self, e: &Effect) {
        if let Some(shown) = &self.shown {
            self.after.share_made(e, shown.world());
        }
        self.before.share_made(e, &self.after);
    }

    /// What the public is told instead of `e`; none for `e` as it is.
    fn told(&mut self, header: &Header, e: &Effect) -> R<Option<Vec<Effect>>> {
        let root = self.after.nodes.get(&self.root);
        if self.grounds.is_none()
            && (header.tiles_in_blocks() || root.is_some_and(|n| marked(&n.fields)))
        {
            let mut grounds = Named::default();
            grounds.begin(&mut self.after)?;
            self.before = self.after.clone();
            self.grounds = Some(grounds);
        }
        let told = match &mut self.shown {
            Some(shown) => shown.follow(header, e, &self.after)?,
            None => None,
        };
        // A world made before there were blocks is turned by this entry, or back, in the middle of what is being told.
        if let Some(on) = Named::turns(e, self.root)
            && !header.tiles_in_blocks()
        {
            let mut list = told.unwrap_or_else(|| vec![e.clone()]);
            let grounds = self.grounds.get_or_insert_default();
            list.extend(grounds.turned(e, &self.after, on)?);
            return Ok(Some(list));
        }
        let Some(grounds) = &mut self.grounds else {
            return Ok(told);
        };
        let list = told.as_deref().unwrap_or(std::slice::from_ref(e));
        Ok(grounds.told(list, &self.after)?.or(told))
    }

    /// The files of large grounds that came to hand since the last call, and every one that the grounds name now.
    fn files(&mut self) -> (Vec<File>, BTreeSet<Hash>) {
        let Some(grounds) = &mut self.grounds else {
            return Default::default();
        };
        (grounds.take(), grounds.named())
    }

    /// Both of the public's states at `sequence`: an entry not told leaves a gap, and what is told instead of one may be
    /// several (`more`: another after the first). The whole world's state checks that the log itself has none.
    fn next(&mut self, sequence: u64, more: bool) {
        if self.shown.is_some() || more {
            self.before.next = sequence;
            self.after.next = sequence;
        }
    }

    /// `made`, unless it is larger than a stored bundle may be: none could read it, and a world ended at each start on
    /// one that was stored. That window is left out of the history: what it gathered is let go, and it gathers nothing
    /// more. Those around it stand alone, each with the whole public state at its start. A window only grows, so the
    /// same ones are left out each time the history is made again.
    fn fitting(&mut self, made: Option<Bundle>) -> Option<Bundle> {
        let made = made?;
        self.weight = made.bytes().len();
        self.weigh_at = BUNDLE_MOST.max(self.weight + WEIGH_AGAIN);
        if self.weight <= BUNDLE_MOST {
            return Some(made);
        }
        let start = made.start;
        self.left_out = Some(start);
        self.unsaid.push(start);
        let key = Key {
            node: self.root,
            level: Level::Sampled,
            audience: Audience::Everyone,
        };
        let nothing = View::new(key, self.header.as_ref()?, &self.redactions);
        let based = self.based.as_mut().and_then(|b| b.open.as_mut());
        if let Some(open) = based.filter(|o| o.start == start) {
            (open.view, open.rows) = (nothing, Vec::new());
        } else if let Some(open) = self.open.as_mut().filter(|o| o.0 == start) {
            open.2 = nothing;
        }
        None
    }
    /// Counts `gathered` more bytes. Once the open window may be too large it is made, to see ([`Bundler::fitting`]):
    /// so it never gathers much more than a bundle may hold, also at a start, which feeds it whole.
    fn weigh(&mut self, gathered: usize) -> R<()> {
        self.weight += gathered;
        if self.weight > self.weigh_at {
            self.open_bundle()?;
        }
        Ok(())
    }

    fn projected(&self, header: &Header, state: &State) -> R<Value> {
        let public = self.redactions.scrub(project(header, state)?);
        replica::stream::public::validate_projection(header, &public)?;
        Ok(public)
    }
    /// The window as a bundle, read in place: the open one is published every few seconds (M20, #5554).
    fn close_based(&self, header: &Header, open: &BasedWindow) -> R<Option<Bundle>> {
        if self.left_out == Some(open.start)
            || open.rows.is_empty() && open.view.output().records.is_empty()
        {
            return Ok(None);
        }
        let terminal = open
            .rows
            .last()
            .and_then(|r| {
                if let Value::Array(r) = r {
                    Some(Value::Array(r[..2].to_vec()))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| {
                Value::Array(vec![Value::Uint(open.cursor.0), Value::Uint(open.cursor.1)])
            });
        let published = open
            .rows
            .last()
            .and_then(|r| {
                if let Value::Array(r) = r {
                    r.get(2)
                } else {
                    None
                }
            })
            .and_then(|v| {
                if let Value::Uint(n) = v {
                    Some(*n)
                } else {
                    None
                }
            });
        let observed = open.observed_digest.clone();
        let observation = map(vec![
            (1, Value::Uint(1)),
            (2, Value::Bytes(header.hash().to_bytes())),
            (3, open.baseline.clone()),
            (
                4,
                Value::Array(vec![Value::Uint(open.cursor.0), Value::Uint(open.cursor.1)]),
            ),
            (5, Value::Array(open.rows.clone())),
            (6, Value::Bytes(observed)),
            (7, terminal),
            (8, Value::Bytes(open.base_hash.to_vec())),
        ]);
        let mut view = open.view.output();
        // Unseen entries advance the internal sampler, but cannot make a private-only public bundle update.
        view.position.sequence = published;
        Bundle::new_based(
            header.hash().to_bytes(),
            open.start,
            WINDOW,
            open.snapshot.clone(),
            view.to_value(),
            observation,
        )
        .map(Some)
    }
    /// Feeds one record of a based archive. With no whole-world copy (M20, #5554): `before` and `after` take each
    /// effect in turn, and `before`'s public projection is kept by rows (#5577): an effect works out, checks and
    /// encodes only the rows it changed, and the world is projected whole only for an effect that takes nodes out or
    /// moves a subtree, or a row that cannot be told alone. The part is not first applied whole to a copy: every
    /// caller stops at a refusal, and an archiver's record was applied whole to its canonical tree before it gets
    /// here.
    fn feed_based(&mut self, header: &Header, record: u64, bytes: &[u8]) -> R<Vec<Bundle>> {
        let part = Part::read(bytes)?;
        if part.header != header.hash().to_bytes() {
            return refuse("header-mismatch", "the part names another header");
        }
        let mut mode = self.based.take().ok_or_else(|| Refusal {
            name: "archive-base",
            detail: "based builder missing".into(),
        })?;
        // What this record adds to the open window: its own bytes, and with each change the changed nodes' whole rows,
        // which can be far more than it.
        let mut gathered = bytes.len();
        let result = (|| {
            let mut done = Vec::new();
            for (offset, whole) in part.effects.iter().enumerate() {
                let told = self.told(header, whole)?;
                let told = told.as_deref().unwrap_or(std::slice::from_ref(whole));
                for (k, e) in told.iter().enumerate() {
                    self.next(e.envelope.sequence, k > 0);
                    self.after.apply_entry(header, e)?;
                    let start = match mode.anchor {
                        Some(anchor) => e
                            .envelope
                            .at
                            .checked_sub(anchor)
                            .and_then(|n| n.div_euclid(WINDOW).checked_mul(WINDOW))
                            .and_then(|n| anchor.checked_add(n))
                            .ok_or_else(|| Refusal {
                                name: "history-window",
                                detail: "rolling range overflow".into(),
                            })?,
                        None => e.envelope.at,
                    };
                    let start = not_before(mode.open.as_ref().map(|o| o.start), start);
                    let same = mode.open.as_ref().is_some_and(|o| o.start == start);
                    let mut probe = (!same).then(|| {
                        View::new(
                            Key {
                                node: self.root,
                                level: Level::Sampled,
                                audience: Audience::Everyone,
                            },
                            header,
                            &self.redactions,
                        )
                    });
                    let view = if same {
                        &mut mode.open.as_mut().expect("open window").view
                    } else {
                        probe.as_mut().expect("candidate view")
                    };
                    let prior = view.output().records.len();
                    let gathers = self.left_out != Some(start);
                    if gathers {
                        view.step(&self.before, e, &self.after, &self.redactions)?;
                    }
                    let kept = view.output().records.len() != prior;
                    let thinned = matches!(&e.body,replica::effects::Body::Changes(cs) if !cs.is_empty() && cs.iter().all(|c|matches!(&c.change,replica::effects::Change::Motion(_))))
                        && !kept;
                    let rows = match (&self.public, touched(e, &self.before)) {
                        (Some(p), Some(t)) if !self.stale => {
                            p.rows(header, &self.after, &self.redactions, &t)
                        }
                        _ => None,
                    };
                    if thinned {
                        // Never observed: its rows are taken in if they can be told alone; if not, `before`'s projection
                        // is worked out whole when it is next needed.
                        match (self.public.as_mut(), rows) {
                            (Some(p), Some(r)) => p.commit(r),
                            _ => self.stale = true,
                        }
                        self.before.apply_entry(header, e)?;
                        continue;
                    }
                    if self.public.is_none() || self.stale {
                        let v = self.projected(header, &self.before)?;
                        match &mut self.public {
                            Some(p) => {
                                let r = p.whole(header, &self.before, v)?;
                                p.commit(r);
                            }
                            None => self.public = Some(Projection::new(header, &self.before, v)?),
                        }
                        self.stale = false;
                    }
                    let rows = match rows {
                        Some(r) => r,
                        None => {
                            let v = self.projected(header, &self.after)?;
                            self.public.as_ref().expect("projected").whole(
                                header,
                                &self.after,
                                v,
                            )?
                        }
                    };
                    let observe = kept || self.public.as_ref().expect("projected").changes(&rows);
                    if observe {
                        mode.anchor.get_or_insert(e.envelope.at);
                        if !same {
                            let public = self.public.as_mut().expect("projected");
                            public.observed();
                            let old = public.value()?;
                            let observed_digest = public.digest();
                            if let Some(open) = mode.open.take() {
                                let made = self.close_based(header, &open)?;
                                drop(open);
                                done.extend(self.fitting(made));
                            }
                            (self.weight, self.weigh_at) = (0, BUNDLE_MOST);
                            mode.open = Some(BasedWindow {
                                start,
                                snapshot: public_snapshot(
                                    &replica::history::seek::live_observation(header, &old)?,
                                    &self.redactions,
                                ),
                                view: probe.take().expect("candidate view"),
                                baseline: old,
                                observed_digest,
                                cursor: (record, offset as u64),
                                rows: Vec::new(),
                                base_hash: mode.base_hash,
                            });
                        }
                        let public = self.public.as_mut().expect("projected");
                        public.commit(rows);
                        let delta = public.observe()?;
                        let next = public.digest();
                        let open = mode.open.as_mut().expect("observation window");
                        let prior = std::mem::replace(&mut open.observed_digest, next.clone());
                        if gathers {
                            gathered += encoded_len(&delta);
                            open.rows.push(Value::Array(vec![
                                Value::Uint(record),
                                Value::Uint(offset as u64 + 1),
                                Value::Uint(e.envelope.sequence),
                                int(e.envelope.at),
                                Value::Bytes(prior),
                                Value::Bytes(next),
                                delta,
                            ]));
                        }
                    } else {
                        self.public.as_mut().expect("projected").commit(rows);
                    }
                    self.before.apply_entry(header, e)?;
                    self.share(e);
                }
                self.next(whole.envelope.sequence + 1, false);
            }
            Ok(done)
        })();
        self.based = Some(mode);
        if result.is_ok() {
            self.weigh(gathered)?;
        }
        result
    }

    fn close(&mut self) -> R<Option<Bundle>> {
        let (Some((start, state, view)), Some(h)) = (self.open.take(), &self.header) else {
            return Ok(None);
        };
        let out = view.output();
        if out.records.is_empty() || self.left_out == Some(start) {
            return Ok(None);
        }
        let snapshot = public_snapshot(&state, &self.redactions);
        let made = Bundle::new(h.hash().to_bytes(), start, WINDOW, snapshot, out.to_value())?;
        Ok(self.fitting(Some(made)))
    }

    /// Feeds one record (a T6 part, named by `header`); returns the bundles it closed.
    pub fn feed(&mut self, header: &Header, bytes: &[u8]) -> R<Vec<Bundle>> {
        let mut done = Vec::new();
        if self.header.as_ref().map(|h| h.hash()) != Some(header.hash()) {
            done.extend(self.close()?);
            self.header = Some(header.clone());
        }
        let part = Part::read(bytes)?;
        for whole in &part.effects {
            let told = self.told(header, whole)?;
            let told = told.as_deref().unwrap_or(std::slice::from_ref(whole));
            for (k, e) in told.iter().enumerate() {
                self.next(e.envelope.sequence, k > 0);
                let start = e.envelope.at.div_euclid(WINDOW) * WINDOW;
                let start = not_before(self.open.as_ref().map(|(s, _, _)| *s), start);
                if self.open.as_ref().is_some_and(|(s, _, _)| *s != start) {
                    done.extend(self.close()?);
                }
                if self.open.is_none() {
                    let key = Key {
                        node: self.root,
                        level: Level::Sampled,
                        audience: Audience::Everyone,
                    };
                    let view = View::new(key, header, &self.redactions);
                    self.open = Some((start, self.before.clone(), view));
                    (self.weight, self.weigh_at) = (0, BUNDLE_MOST);
                }
                self.after.apply_entry(header, e)?;
                if let Some((start, _, v)) = &mut self.open
                    && self.left_out != Some(*start)
                {
                    v.step(&self.before, e, &self.after, &self.redactions)?;
                }
                self.before.apply_entry(header, e)?;
                self.share(e);
            }
            self.next(whole.envelope.sequence + 1, false);
        }
        self.weigh(bytes.len())?;
        Ok(done)
    }

    /// The open window as a bundle, left open: a running world's latest minute, published before it closes. None where
    /// it is left out ([`Bundler::fitting`]).
    pub fn open_bundle(&mut self) -> R<Option<Bundle>> {
        let made = self.clone_open()?;
        Ok(self.fitting(made))
    }
    fn clone_open(&self) -> R<Option<Bundle>> {
        if self.based.is_some() {
            return self.clone_based_open();
        }
        let (Some((start, state, view)), Some(h)) = (&self.open, &self.header) else {
            return Ok(None);
        };
        if self.left_out == Some(*start) {
            return Ok(None);
        }
        let out = view.output();
        if out.records.is_empty() {
            return Ok(None);
        }
        Bundle::new(
            h.hash().to_bytes(),
            *start,
            WINDOW,
            public_snapshot(state, &self.redactions),
            out.to_value(),
        )
        .map(Some)
    }
    fn clone_based_open(&self) -> R<Option<Bundle>> {
        match self.based.as_ref().and_then(|m| m.open.as_ref()) {
            Some(open) => self.close_based(self.header.as_ref().expect("based header"), open),
            None => Ok(None),
        }
    }

    /// Closes the open window (at shutdown).
    pub fn finish(&mut self) -> R<Option<Bundle>> {
        if self.based.is_some() {
            return self.open_bundle();
        }
        self.close()
    }
}

/// The most bytes a stored bundle may inflate to, as for an archive object.
const BUNDLE_MOST: usize = INFLATE_MOST;

/// A window that fits, near the most, is made again only once it gathered this many more bytes: what the public is not
/// told counts as well, and each making takes a third of a second.
const WEIGH_AGAIN: usize = 4 << 20;

/// A bundle's stored bytes (#3284): deflate (RFC 1951) of its bytes. Its snapshot is most of a quiet minute's bundle
/// and deflates to about a twentieth; the index names the hash of the bytes before, so a bundle made again from the
/// archive is checked by what it holds, not by how it was compressed.
pub fn bundle_stored(b: &Bundle) -> Vec<u8> {
    compress_to_vec(b.bytes(), 6)
}

/// The refusal of a stored bundle that is whole and holds more than one may: an older build's, for none is made now
/// ([`Bundler::fitting`]). A start passes over it; a damaged one, `history-inflate`, ends it.
pub const TOO_LARGE: &str = "history-too-large";

/// A bundle's bytes from its stored bytes, inflated up to a limit; check them by the hash its index names.
pub fn bundle_body(stored: &[u8]) -> R<Vec<u8>> {
    bundle_body_named(stored, None)
}

/// [`bundle_body`], of a bundle whose key says its SHA-256, in hex. Only one that reaches the limit is asked for it: it
/// is [`TOO_LARGE`] when it is whole and the one its key names, else as damaged as any other.
pub fn bundle_body_named(stored: &[u8], named: Option<&str>) -> R<Vec<u8>> {
    // Of the fault only its name is said: it holds all that was inflated too.
    let fault = match decompress_to_vec_with_limit(stored, BUNDLE_MOST) {
        Ok(body) => return Ok(body),
        Err(e) => e.status,
    };
    let is = |hash: [u8; 32]| named.is_none_or(|n| replica::encode::to_hex(&hash) == n);
    if fault == TINFLStatus::HasMoreOutput && inflated_hash(stored).is_some_and(is) {
        return refuse(TOO_LARGE, format!("it holds more than {BUNDLE_MOST} bytes"));
    }
    refuse("history-inflate", format!("{fault:?}"))
}

/// The SHA-256 of what `stored` inflates to, however much, a piece at a time and none kept; none when it is damaged or
/// ends too early.
fn inflated_hash(stored: &[u8]) -> Option<[u8; 32]> {
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let (mut rest, mut piece, mut hash) = (stored, vec![0; 1 << 16], Sha256::default());
    loop {
        let did = inflate(&mut state, rest, &mut piece, MZFlush::None);
        hash.update(&piece[..did.bytes_written]);
        rest = &rest[did.bytes_consumed..];
        match did.status {
            Ok(MZStatus::StreamEnd) => return Some(hash.finish()),
            Ok(_) if did.bytes_written + did.bytes_consumed > 0 => {}
            _ => return None,
        }
    }
}

/// The start of a bundle stored under its content's hash, `<start>-<hash>`; none of one under its start alone.
fn hashed_start(key: &str) -> Option<&str> {
    let name = key.rsplit('/').next()?;
    let at = name.len().checked_sub(65)?;
    (name.as_bytes()[at] == b'-').then(|| &name[..at])
}

/// A stored bundle's row in its day's index: its start, its key and its hash.
struct Shelved {
    start: i64,
    key: String,
    hash: [u8; 32],
}

/// A bundle object that a start found in the store: its window's start, and what the store's list says it holds.
struct Found {
    start: i64,
    tag: Tag,
}

/// The most older copies one call of [`Shelf::let_go`] removes. A store that refused for a day leaves thousands due at
/// once; what is to be saved, and a stop's last window, wait for one call and not for all of them.
pub const LET_GO_MOST: usize = 16;

/// How far an older copy of an open minute is on its way out ([`Shelf::let_go`]).
enum Older {
    /// The stored index may name it still.
    Named,
    /// The stored index names a newer one.
    Unnamed,
    /// It has for as long as this, at least.
    Since(std::time::Instant),
}

/// Stores bundles and a day index per day (rule 3).
pub struct Shelf<S: Store> {
    pub store: S,
    prefix: String,
    day: Option<(DayIndex, Option<String>)>,
    /// The day after the newest indexed, whose empty index is written ahead ([`Shelf::write_ahead`]), with that
    /// index's ETag when this shelf wrote it.
    ahead: Option<(i64, Option<String>)>,
    /// The ETag of each view written here (V4's event index and coarse levels), to write over it.
    etags: BTreeMap<String, String>,
    pub writes: Writes,
    /// The bundles made again that the store has as they were made, by its list, so neither sent nor read (#10008).
    pub found: u64,
    based: bool,
    /// #8939: the bundle objects a start found that this run has not made again. Once the run has passed a window it did
    /// not make, its object is gone from its day's index and the store ([`Shelf::drop_stale`]).
    stale: BTreeMap<String, Found>,
    /// #12168: where the newest minute begins that a start found named in a day's index, or an edge has named since; how far
    /// this run has come, whether it is still making again what was there ([`Archiver::catching_up`]), and the days whose
    /// stored index says so.
    last_named: Option<i64>,
    reached: Option<i64>,
    catching: bool,
    unsure: BTreeSet<i64>,
    /// The time before which everything is stored, by what an edge made of the latest minutes meanwhile (`live.rs`).
    told: Option<i64>,
    /// The files of large grounds in the store, by key, once it was asked for them.
    grounds: Option<BTreeSet<String>>,
    /// #10267: the bundles under their hash that a newer one of the same minute took the place of ([`Shelf::let_go`]).
    /// And what the mark thins (#10378).
    older: BTreeMap<String, Older>,
    /// #10378: the minutes and the files of large grounds this run has made, and the mark ([`Shelf::thin`]).
    kept: thin::Kept,
}

/// Where the files of large grounds lie, each by its hash (#10197): beside the bundles, whose readers may read them. A
/// new form of these files takes a folder of its own: a build that does not know the form counts them as damaged here,
/// and a start removes damaged ones (#10378).
pub const GROUNDS: &str = "history/f/";

impl<S: Store> Shelf<S> {
    pub fn new(store: S, prefix: &str) -> Shelf<S> {
        Shelf {
            store,
            prefix: prefix.to_owned(),
            day: None,
            ahead: None,
            etags: BTreeMap::new(),
            writes: Writes::default(),
            found: 0,
            based: false,
            stale: BTreeMap::new(),
            last_named: None,
            reached: None,
            catching: false,
            unsure: BTreeSet::new(),
            told: None,
            grounds: None,
            older: BTreeMap::new(),
            kept: thin::Kept::new(i64::MIN),
        }
    }

    /// #8939: every bundle object in the store, by key, with its window's start (`<start>` or `<start>-<hash>`).
    fn bundle_objects(&self) -> R<BTreeMap<String, Found>> {
        Ok(self
            .store
            .listed(&format!("{}bundles/", self.prefix))?
            .into_iter()
            .filter_map(|(key, tag)| {
                let name = key.rsplit('/').next()?;
                let start = hashed_start(&key).unwrap_or(name);
                let start = start.parse::<i64>().ok()?;
                Some((key, Found { start, tag }))
            })
            .collect())
    }

    /// #8939: notes every bundle that is there now, for the remake that begins ([`Shelf::drop_stale`]).
    fn find_bundles(&mut self) -> R<()> {
        self.stale = self.bundle_objects()?;
        Ok(())
    }

    /// #12168: the times of the index `ix` that its rows may not tell of yet, while the run makes again what was there: from
    /// each minute the store has and no row names to the next row, until the run has passed it; and from the last row of
    /// the last day on, for a world that was killed had more to save than it had saved, or from where an edge has told of
    /// everything before (`live.rs`). Nothing else says how far the past is sure, and this stays so if the run ends here.
    fn unsure_of(&self, ix: &DayIndex) -> Vec<(i64, Option<i64>)> {
        if !self.catching {
            return Vec::new();
        }
        let named: BTreeSet<i64> = ix.bundles.iter().map(|(start, _, _)| *start).collect();
        let passed = |start: i64| {
            self.reached
                .is_some_and(|r| start.saturating_add(WINDOW) <= r)
        };
        let of_day = format!("{}bundles/{:08}/", self.prefix, ix.day);
        let there = self.stale.range(of_day.clone()..);
        let there = there.take_while(|(key, _)| key.starts_with(&of_day));
        let mut lacks: BTreeSet<i64> = there
            .map(|(_, found)| found.start)
            .filter(|s| !named.contains(s) && !passed(*s) && !self.thins(*s))
            .collect();
        // A day is the last until another one has a row, also where the store has a minute of the other: this one's last row may
        // be half a minute, and no list would say that the other's first one is not there yet.
        let indexed = self.day.as_ref().map(|(ix, _)| ix.day);
        let last_day = self.last_named.map(day_of).max(indexed);
        if last_day == Some(ix.day) {
            lacks.extend(self.told.max(named.last().copied()));
        }
        let mut out: Vec<(i64, Option<i64>)> = Vec::new();
        for from in lacks {
            let to = named.range(from.saturating_add(1)..).next().copied();
            if out.last().is_none_or(|(_, before)| *before != to) {
                out.push((from, to));
            }
        }
        out
    }

    /// #12168: the run begins to make again what was there: each day's index says from now on which times it may not tell
    /// of yet. One read for each day, and a write only where that says something new.
    fn catching_up(&mut self) -> R<()> {
        if self.stale.is_empty() {
            return Ok(());
        }
        self.catching = true;
        self.last_named = self.last_named.max(self.newest_named()?);
        let days = self.stale.values().map(|f| f.start);
        let days: BTreeSet<i64> = days.chain(self.last_named).map(day_of).collect();
        for day in days {
            self.say_unsure(day)?;
        }
        Ok(())
    }

    /// #12168: the run has taken all that the world had saved: no index is unsure of anything any more.
    fn caught_up(&mut self) -> R<()> {
        self.catching = false;
        for day in std::mem::take(&mut self.unsure) {
            self.say_unsure(day)?;
        }
        Ok(())
    }

    /// Writes the stored index of `day` again where what it is unsure of has changed. One that cannot be read is left to the
    /// run, which writes it over.
    fn say_unsure(&mut self, day: i64) -> R<()> {
        if self.day.as_ref().is_some_and(|(ix, _)| ix.day == day) {
            return self.write_index();
        }
        let key = self.index_key(day);
        let stored = self.store.get(&key)?;
        let etag = stored.as_ref().map(|o| o.etag.clone());
        let read = stored.map(|o| DayIndex::read(&o.bytes)).transpose();
        let Ok(was) = read else { return Ok(()) };
        let mut ix = was.unwrap_or_else(|| DayIndex {
            day,
            ..DayIndex::default()
        });
        let unsure = self.unsure_of(&ix);
        self.notes_unsure(day, &unsure);
        if ix.unsure != unsure {
            ix.unsure = unsure;
            put(&self.store, &key, &ix.to_bytes()?, etag.as_deref())?;
            self.writes.indexes += 1;
        }
        Ok(())
    }

    fn notes_unsure(&mut self, day: i64, unsure: &[(i64, Option<i64>)]) {
        match unsure {
            [] => self.unsure.remove(&day),
            _ => self.unsure.insert(day),
        };
    }

    /// #10267: removes the older copies of open minutes that the stored index has not named for `grace` at `now` (the
    /// caller's clock, counted from the first call after that index), once `may` allows it, at most [`LET_GO_MOST`] of them,
    /// and none that `named` says another index than the stored one names still, which is due after `grace` once more; how
    /// many. A running world publishes its open minute every few seconds, each time whole and under a new hash, and only a
    /// start removed what it left. Never what the index names, nor a finished minute under its start alone. At the first refusal it ends:
    /// that copy and the others due are due again after `grace` once more. What a stop leaves, the next start removes
    /// ([`Shelf::drop_stale`]).
    pub fn let_go(
        &mut self,
        now: std::time::Instant,
        grace: std::time::Duration,
        named: impl FnOnce(&S) -> BTreeSet<String>,
        may: impl FnOnce(&S) -> R<()>,
    ) -> R<usize> {
        let mut due = Vec::new();
        for (key, at) in &mut self.older {
            match at {
                Older::Unnamed => *at = Older::Since(now),
                Older::Since(at) if now.saturating_duration_since(*at) >= grace => {
                    due.push(key.clone());
                }
                Older::Named | Older::Since(_) => {}
            }
        }
        if !due.is_empty() {
            let named = named(&self.store);
            due.retain(|key| {
                let still = named.contains(key);
                if still {
                    self.older.insert(key.clone(), Older::Since(now));
                }
                !still
            });
        }
        if due.is_empty() {
            return Ok(0);
        }
        let mut gone = 0;
        let done = may(&self.store).and_then(|()| {
            for key in due.iter().take(LET_GO_MOST) {
                // Whatever the answer is, or if it is lost, it may be gone: made again, it is written again (#10008).
                self.stale.remove(key);
                match self.store.delete(key) {
                    Err(e) if e.name != "store-cannot-delete" => return Err(e),
                    _ => gone += 1,
                }
            }
            Ok(gone)
        });
        for key in &due[..gone] {
            self.older.remove(key);
        }
        if done.is_err() {
            for key in &due[gone..] {
                self.older.insert(key.clone(), Older::Since(now));
            }
        }
        done
    }

    /// #8939: each stale bundle whose window ended by `reached`, the latest time the run has fed, and that the run did
    /// not write again is a window the remake no longer has: its row leaves its day's index, which is written again,
    /// then its object leaves the store, a while later where it is the mark that the run went by (#10378). Nothing goes
    /// before the run has fed a part. A store that cannot delete keeps the object, which no index then names. The
    /// window `left_out` as too large need not have ended: a world that stopped in it, and stands still, would go on
    /// naming the one an older build stored, which no reader has.
    fn drop_stale(&mut self, reached: Option<i64>, left_out: Option<i64>) -> R<()> {
        let Some(reached) = reached else {
            return Ok(());
        };
        let gone: Vec<(String, i64)> = self
            .stale
            .iter()
            .filter(|(_, found)| {
                found.start.saturating_add(WINDOW) <= reached || left_out == Some(found.start)
            })
            .map(|(k, found)| (k.clone(), found.start))
            .collect();
        let mut days: BTreeMap<i64, BTreeSet<String>> = BTreeMap::new();
        for (key, start) in &gone {
            self.stale.remove(key);
            days.entry(day_of(*start)).or_default().insert(key.clone());
        }
        for (day, keys) in days {
            self.unname(day, &keys)?;
        }
        for (key, start) in gone {
            self.older.remove(&key);
            if self.thins(start) {
                self.older.insert(key, Older::Unnamed);
                continue;
            }
            match self.store.delete(&key) {
                Err(e) if e.name != "store-cannot-delete" => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    fn new_based(store: S, prefix: &str) -> Self {
        let mut shelf = Self::new(store, prefix);
        shelf.based = true;
        shelf
    }

    /// Writes a view of the event index or the coarse levels (V4) at `key` under the prefix, over its last version.
    pub fn put_view(&mut self, key: &str, bytes: &[u8]) -> R<()> {
        let key = format!("{}{key}", self.prefix);
        if self.based
            && !self.etags.contains_key(&key)
            && let Some(old) = self.store.get(&key)?
        {
            self.etags.insert(key.clone(), old.etag);
        }
        let e = put(
            &self.store,
            &key,
            bytes,
            self.etags.get(&key).map(String::as_str),
        )?;
        self.etags.insert(key, e);
        self.writes.views += 1;
        Ok(())
    }

    fn index_key(&self, day: i64) -> String {
        format!("{}bundles/{day:08}/index", self.prefix)
    }

    fn write_index(&mut self) -> R<()> {
        let Some(day) = self.day.as_ref().map(|(ix, _)| ix.day) else {
            return Ok(());
        };
        let key = self.index_key(day);
        let unsure = (self.day.as_ref()).map_or(Vec::new(), |(ix, _)| self.unsure_of(ix));
        let said = self.day.as_ref().and_then(|(ix, _)| ix.thinned);
        let thinned = self.thinned_of(day, said);
        self.notes_unsure(day, &unsure);
        let Some((ix, etag)) = &mut self.day else {
            return Ok(());
        };
        ix.thinned = thinned;
        ix.unsure = unsure;
        let e = put(&self.store, &key, &ix.to_bytes()?, etag.as_deref())?;
        self.writes.indexes += 1;
        if let Some((_, etag)) = &mut self.day {
            *etag = Some(e);
        }
        // Those still named are of this day: a row of another day comes after this one's index is written.
        for at in self.older.values_mut() {
            if matches!(at, Older::Named) {
                *at = Older::Unnamed;
            }
        }
        self.write_ahead(day + 1)
    }

    /// The next day's index, empty, written ahead of its first bundle when none is there yet, once a day: a reader of
    /// a day that has begun finds its index (no bundle yet sends a seek to the day before) rather than none, in its
    /// first minute or while the world is still. An index already there is left as it is.
    fn write_ahead(&mut self, day: i64) -> R<()> {
        if self.ahead.as_ref().is_some_and(|(d, _)| *d >= day) {
            return Ok(());
        }
        let key = self.index_key(day);
        let etag = match self.store.get(&key)? {
            Some(_) => None,
            None => {
                let empty = DayIndex {
                    day,
                    ..DayIndex::default()
                };
                let e = put(&self.store, &key, &empty.to_bytes()?, None)?;
                self.writes.indexes += 1;
                Some(e)
            }
        };
        self.ahead = Some((day, etag));
        Ok(())
    }

    pub fn put(&mut self, b: &Bundle) -> R<()> {
        self.put_keyed(b, b.observation.is_some())
    }
    /// An open window's bundle: written under its content hash, so a later publish of the same window (or its close)
    /// never writes over it; the day index keeps one row per start, the newest.
    pub fn put_open(&mut self, b: &Bundle) -> R<()> {
        self.put_keyed(b, true)
    }
    fn put_keyed(&mut self, b: &Bundle, hashed: bool) -> R<()> {
        if !self.admits(b.start)? {
            return Ok(());
        }
        let day = day_of(b.start);
        if self.day.as_ref().is_some_and(|(ix, _)| ix.day != day) {
            self.write_index()?;
            self.day = None;
        }
        let key = self.bundle_key(b, hashed);
        let stored = bundle_stored(b);
        self.kept.weighs(b.start, &stored);
        // #10008: a start makes every window again, and the store's list says which of them it has as they were made.
        if self.stale.remove(&key).is_some_and(|f| f.tag.is(&stored)) {
            self.found += 1;
        } else {
            if hashed {
                immutable_store(&self.store, &key, &stored)?;
            } else {
                put(&self.store, &key, &stored, None)?;
            }
            self.writes.bundles += 1;
        }
        self.index_row(Shelved {
            start: b.start,
            key,
            hash: b.hash(),
        })
    }

    fn bundle_key(&self, b: &Bundle, hashed: bool) -> String {
        self.key_of(b.start, &b.hash(), hashed)
    }

    fn key_of(&self, start: i64, hash: &[u8; 32], hashed: bool) -> String {
        let key = format!("{}bundles/{:08}/{start:020}", self.prefix, day_of(start));
        if hashed {
            format!("{key}-{}", replica::encode::to_hex(hash))
        } else {
            key
        }
    }

    /// A bundle written under its content hash, which no index names yet (#7722): a re-derivation writes each one as
    /// it is made and keeps only its row, so what it holds does not grow with the history. Its day index is written
    /// with [`Shelf::index_row`] once every bundle is made, and until then `stale` keeps it. One that the store has as
    /// it was made is not sent (#10008).
    fn put_unindexed(&mut self, b: &Bundle) -> R<Shelved> {
        let (key, stored) = (self.bundle_key(b, true), bundle_stored(b));
        self.kept.weighs(b.start, &stored);
        if self.stale.get(&key).is_some_and(|f| f.tag.is(&stored)) {
            self.found += 1;
        } else {
            immutable_store(&self.store, &key, &stored)?;
            self.writes.bundles += 1;
        }
        Ok(Shelved {
            start: b.start,
            key,
            hash: b.hash(),
        })
    }

    /// A stored bundle's row in its day's index (written when the day changes, or at [`Shelf::flush`]).
    fn index_row(&mut self, row: Shelved) -> R<()> {
        let Shelved { start, key, hash } = row;
        let day = day_of(start);
        if self.day.as_ref().is_some_and(|(ix, _)| ix.day != day) {
            self.write_index()?;
            self.day = None;
        }
        if self.day.is_none() {
            let existing = self.store.get(&self.index_key(day))?;
            // The empty index written ahead for this day is written over by its ETag.
            let ahead = self
                .ahead
                .as_ref()
                .filter(|(d, _)| *d == day)
                .and_then(|(_, e)| e.clone());
            self.day = Some(match existing {
                Some(object) if self.based => (DayIndex::read(&object.bytes)?, Some(object.etag)),
                // #12168: a remake goes on from the rows that are there, each until it is made again or the run has passed
                // it ([`Shelf::drop_stale`]): begun empty, a day's index named an older minute than the one asked for until
                // the remake had come to it. One that cannot be read is written over.
                Some(object) => {
                    let mut ix = DayIndex::read(&object.bytes).unwrap_or_default();
                    ix.day = day;
                    ix.bundles.retain(|(_, k, _)| self.stale.contains_key(k));
                    (ix, Some(object.etag))
                }
                None => (
                    DayIndex {
                        day,
                        ..DayIndex::default()
                    },
                    ahead,
                ),
            });
        }
        let (ix, _) = self.day.as_mut().expect("day index");
        self.older.remove(&key);
        for (_, k, _) in ix
            .bundles
            .iter()
            .filter(|(s, k, _)| *s == start && *k != key)
        {
            if hashed_start(k).is_some() {
                self.older.insert(k.clone(), Older::Named);
            }
        }
        ix.bundles.retain(|(s, _, _)| *s != start);
        ix.bundles.push((start, key, hash));
        ix.bundles.sort_by_key(|(start, _, _)| *start);
        Ok(())
    }

    /// Writes the open day's index (at shutdown; the day may gain bundles later, and its index is then rewritten).
    pub fn flush(&mut self) -> R<()> {
        self.write_index()
    }
}

/// A record handed to the archiver: its number in the log and its bytes.
pub type Record = (u64, Vec<u8>);

/// The packer, the bundler and the shelf together, as a world runs them.
pub struct Archiver<S: Store> {
    pub packer: Packer<S>,
    pub shelf: Shelf<S>,
    bundler: Bundler,
    indexer: Indexer,
    /// The kinds whose contents the public event index says nothing of (#8801).
    closed: ClosedKinds,
    /// The fields the bundles say nothing of ([`Bundler::keeping_fields`]).
    kept: Option<KeptFields>,
    header: Header,
    /// A based archive's canonical tree and base. Its records are not kept here (M20, #5554): the store and the
    /// packer's open object hold them.
    based: Option<(Tree, Base)>,
    /// #8870: the public index files an unbased start found, each with where its span starts, not yet written again
    /// by the remake. Emptied if the first part fed is not part 0: that is no remake.
    stale: BTreeMap<String, i64>,
    /// The latest time of the parts fed so far, once one is.
    reached: Option<i64>,
    /// The uploads the parts fed so far name (`past.rs`).
    past: past::PastUploads,
    /// The edge it follows until it has caught up (`live.rs`).
    following: live::Following,
}

impl<S: Store + Clone> Archiver<S> {
    /// An unbased archive: every start makes its public index again from part 0 (rule 9).
    pub fn open(store: S, prefix: &str, header: &Header, root: Id, kind: Name) -> R<Archiver<S>> {
        let stale = store
            .list(&format!("{prefix}history/{PUBLIC}/"))?
            .into_iter()
            .filter_map(|key| {
                let relative = key.strip_prefix(prefix)?.to_owned();
                view_starts(&relative).map(|at| (relative, at))
            })
            .collect();
        let mut shelf = Shelf::new(store.clone(), prefix);
        shelf.read_mark()?;
        shelf.find_bundles()?;
        Ok(Archiver {
            packer: Packer::open(store, prefix, header.stored(), root, kind.clone())?,
            shelf,
            bundler: Bundler::new(root, kind),
            indexer: Indexer::default(),
            closed: ClosedKinds::default(),
            kept: None,
            header: header.clone(),
            based: None,
            stale,
            reached: None,
            past: past::PastUploads::default(),
            following: live::Following::default(),
        })
    }
    /// An unbased archive just opened, its event index to say nothing of what goes into a thing of a `closed` kind
    /// (#8801). A based one is given them as it opens, where it derives its index.
    pub fn keeping(self, closed: ClosedKinds) -> Archiver<S> {
        self.keeping_fields(closed, None)
    }
    /// [`Archiver::keeping`], its bundles to say nothing either of the fields `kept` names
    /// ([`Bundler::keeping_fields`]).
    pub fn keeping_fields(mut self, closed: ClosedKinds, kept: Option<KeptFields>) -> Archiver<S> {
        self.indexer = Indexer::new(Redactions::default(), closed.clone());
        self.bundler = self.bundler.keeping_fields(closed.clone(), kept.clone());
        self.closed = closed;
        self.kept = kept;
        self
    }
}

impl<S: Store + Clone> Archiver<S> {
    /// The original durable base wins on reopen; a newer ordinary checkpoint never replaces it.
    pub fn open_based(store: S, prefix: &str, candidate: &Base) -> R<Self> {
        Self::open_based_with_redactions(
            store,
            prefix,
            candidate,
            Redactions::default(),
            ClosedKinds::default(),
        )
    }
    pub fn open_based_with_redactions(
        store: S,
        prefix: &str,
        candidate: &Base,
        redactions: Redactions,
        closed: ClosedKinds,
    ) -> R<Self> {
        Self::open_based_keeping(store, prefix, candidate, redactions, closed, None, None)
    }
    /// [`Archiver::open_based_with_redactions`], its bundles to say nothing either of the fields `kept` names
    /// ([`Bundler::keeping_fields`]); the latest minutes are there while it opens where `edge` starts one (`live.rs`).
    pub fn open_based_keeping(
        store: S,
        prefix: &str,
        candidate: &Base,
        redactions: Redactions,
        closed: ClosedKinds,
        kept: Option<KeptFields>,
        edge: Option<live::Starts<'_, S>>,
    ) -> R<Self> {
        let checked = Base::read(&candidate.header, &candidate.checkpoint)?;
        if checked.record != candidate.record {
            return refuse("archive-base-mismatch", "checkpoint cursor differs");
        }
        let fetched = if store.get(&format!("{prefix}archive/head"))?.is_some() {
            Some(fetch(&store, prefix)?)
        } else {
            None
        };
        let base = match &fetched {
            Some(f) => f.base.clone().ok_or_else(|| Refusal {
                name: "archive-unbased-head",
                detail: "cannot implicitly convert a legacy archive".into(),
            })?,
            None => candidate.clone(),
        };
        if base.header != candidate.header {
            return refuse("archive-base-mismatch", "current world header differs");
        }
        let header = Header::read(&base.header)?;
        let canonical = match &fetched {
            Some(f) => restore(f)?,
            None => base.tree()?,
        };
        let mut out = Self {
            packer: Packer::open_based(store.clone(), prefix, &base)?,
            shelf: Shelf::new_based(store, prefix),
            bundler: Bundler::from_base_with_redactions(&base, redactions.clone())?
                .keeping_fields(closed.clone(), kept.clone()),
            indexer: Indexer::new(redactions.clone(), closed.clone()),
            closed,
            kept,
            header,
            based: Some((canonical, base)),
            stale: BTreeMap::new(),
            reached: None,
            past: past::PastUploads::default(),
            following: live::Following::default(),
        };
        out.shelf.read_mark()?;
        let segments = fetched.map(|f| f.segments).unwrap_or_default();
        out.rederive(redactions, &segments, edge)?;
        Ok(out)
    }
}

impl<S: Store> Archiver<S> {
    /// Takes record `n` of the log, once durable.
    pub fn source_cursor(&self) -> u64 {
        self.packer.next
    }
    /// Records `..durable_cursor()` are in closed objects the head reaches: a reopen resumes from here (#3837).
    pub fn durable_cursor(&self) -> u64 {
        self.packer.open_first
    }
    pub fn is_based(&self) -> bool {
        self.based.is_some()
    }
    /// Every upload the records taken so far name, also one no definition names now; `None` when the records did not
    /// begin with the world's first (`past.rs`).
    pub fn past_uploads(&self) -> Option<&BTreeSet<String>> {
        self.past.names()
    }
    /// When world time `at` was, in real time (µs from the Unix epoch), by the time mapping of the records taken so far.
    /// A copied world's own clock begins at the copy; with no mapping yet, world time is real time, as the world itself
    /// starts (E7b).
    pub fn real_at(&self, at: i64) -> Option<i64> {
        let time = &self.bundler.world().time;
        let mapping = time.iter().rev().find_map(|t| match t {
            TimeEffect::Mapping(m) => Some(*m),
            _ => None,
        });
        mapping.map_or(Some(at), |m| {
            Line::new(m.real_us, m.world_us, m.rate()).x_of(at).ok()
        })
    }
    pub fn source_base(&self) -> u64 {
        self.based.as_ref().map_or(0, |(_, base)| base.record)
    }
    /// The existing authoritative text Store is consulted by the caller before publication. Rebuild only the
    /// derived public views when that list changes; private base/source and old hash-addressed bundles stay exact.
    pub fn refresh_redactions(&mut self, redactions: Redactions) -> R<bool> {
        self.refresh_redactions_inner(redactions, false)
    }
    fn refresh_redactions_inner(&mut self, redactions: Redactions, force: bool) -> R<bool> {
        if self.based.is_none() || (!force && self.bundler.redactions.hash() == redactions.hash()) {
            return Ok(false);
        }
        // The records since the base, read back from the store: none are kept in memory (M20, #5554).
        let segments = if self
            .shelf
            .store
            .get(&format!("{}archive/head", self.shelf.prefix))?
            .is_some()
        {
            fetch(&self.shelf.store, &self.shelf.prefix)?.segments
        } else {
            Vec::new()
        };
        // What an edge made goes by the redactions as they were.
        self.following = live::Following::default();
        self.rederive(redactions, &segments, None)?;
        Ok(true)
    }
    /// Derives the public views again from the base, the closed `segments` and the packer's open object, and
    /// publishes them.
    fn rederive(
        &mut self,
        redactions: Redactions,
        segments: &[Segment],
        edge: Option<live::Starts<'_, S>>,
    ) -> R<()> {
        let Some((_, base)) = &self.based else {
            return Ok(());
        };
        let mut bundler = Bundler::from_base_with_redactions(base, redactions.clone())?
            .keeping_fields(self.closed.clone(), self.kept.clone());
        let mut indexer = Indexer::new(redactions, self.closed.clone());
        let mut past = past::PastUploads::of_base(bundler.world());
        // #8939: every bundle there now, which a window this remake does not write again leaves.
        self.shelf.find_bundles()?;
        self.shelf.made_again();
        if let Some(edge) = edge {
            self.starts(edge)?;
        }
        let mut reached = None;
        // #7722: each bundle is written as it is made, under its content hash, and only its row is kept; no index names
        // it until every bundle is made. Held whole until the last (each with its decoded snapshot), a live fork's
        // 1,150 minutes of history passed its 2 GB limit before the open finished, at every restart.
        let mut rows = Vec::new();
        let mut unhashed = Vec::new();
        let mut keep = |shelf: &mut Shelf<S>,
                        from: &mut Bundler,
                        made: Vec<Bundle>,
                        to: Option<i64>|
         -> R<()> {
            if let Some(first) = made.first() {
                shelf.take_files(from.files(), first.start, to.unwrap_or(i64::MAX))?;
            }
            for b in made {
                if !shelf.admits(b.start)? {
                    continue;
                }
                if b.observation.is_some() {
                    rows.push(shelf.put_unindexed(&b)?);
                } else {
                    unhashed.push(b);
                }
            }
            Ok(())
        };
        let mut views = BTreeMap::new();
        let open = (self.packer.open_first, self.packer.open.as_slice());
        let closed = segments.iter().map(|s| (s.first, s.records.as_slice()));
        for (first, records) in closed.chain([open]) {
            for (offset, raw) in records.iter().enumerate() {
                if sim::recorder::is_input(raw) {
                    sim::recorder::read(raw)?;
                    continue;
                }
                self.following.take(&mut self.shelf)?;
                let part = Part::read(raw)?;
                reached = reached.max(part.effects.iter().map(|e| e.envelope.at).max());
                past.feed(&part.effects);
                let unseen = indexer.unseen(&part.effects, bundler.world());
                let made = bundler.feed_based(&self.header, first + offset as u64, raw)?;
                if !made.is_empty() {
                    keep(&mut self.shelf, &mut bundler, made, reached)?;
                }
                views.extend(indexer.feed(&part.effects, &unseen, bundler.world())?);
            }
        }
        // While the history is made again, a minute half made here never takes the place of the whole one (#12168), the last
        // run's or an edge's: the records after the closed objects' come next, and finish it.
        if !self.shelf.catching {
            let made = bundler.finish()?.into_iter().collect();
            keep(&mut self.shelf, &mut bundler, made, reached)?;
        }
        views.extend(indexer.clone().finish()?);
        // A removed event may leave an old mutable index with no surviving rows. Publish its canonical empty form.
        for key in self
            .shelf
            .store
            .list(&format!("{}history/everyone/", self.shelf.prefix))?
        {
            let Some(relative) = key.strip_prefix(&self.shelf.prefix) else {
                continue;
            };
            if views.contains_key(relative) {
                continue;
            }
            let Some(bytes) = blank_view(relative, &get(&self.shelf.store, &key)?)? else {
                continue;
            };
            views.insert(relative.to_owned(), bytes);
        }
        // Derive/validate everything before publishing any replacement index.
        for row in &rows {
            self.shelf.stale.remove(&row.key);
        }
        for row in rows {
            self.shelf.index_row(row)?;
        }
        for bundle in unhashed {
            self.shelf.put(&bundle)?;
        }
        for (key, bytes) in views {
            self.shelf.put_view(&key, &bytes)?;
        }
        self.shelf.flush()?;
        self.bundler = bundler;
        self.indexer = indexer;
        self.past = past;
        // The remake has finished every window up to the last part it fed: one there it did not write is stale. The parts
        // after it (the log's tail, past the last closed object, which a restart feeds again) have not been fed yet:
        // their windows stay, listed, until the feed passes them (`publish_open`, `flush`).
        self.reached = self.reached.max(reached);
        // An edge's minutes from before it, taken after this, would count as not made again, and go (`live.rs`).
        self.shelf.reached = self.reached;
        self.shelf.drop_stale(self.reached, self.bundler.left_out)
    }
    /// A start whose log is cut (#6761): the log feeds parts from `from`, the cut's note, and the public history (the
    /// bundles and the event index) is first brought there from this epoch's closed objects, parts `..from`, one
    /// object at a time, each checked against its manifest's SHA-256, and published as a start whose log was never cut
    /// publishes them. So the bundles are those of a world that never stopped, and nothing is made up: an object that
    /// is missing, does not check or leaves a gap is refused by name. Nothing to do from part 0, nor for a based
    /// archive, whose open already derives its public history from its base and every closed object.
    pub fn resume_public(&mut self, from: u64) -> R<()> {
        if self.based.is_some() || from == 0 {
            return Ok(());
        }
        if from > self.packer.open_first {
            return refuse(
                "archive-gap",
                format!(
                    "the log starts at part {from}; the closed objects reach part {}",
                    self.packer.open_first
                ),
            );
        }
        let mut rows = self.packer.closed_rows(0)?;
        rows.reverse();
        let mut at = 0;
        for r in rows {
            if at >= from {
                break;
            }
            let object = get(&self.packer.store, &r.key)?;
            if sha256(&object) != r.sha256 {
                return refuse("archive-hash", r.key);
            }
            let s = Segment::read(&object)?;
            if r.first != at || s.first != at || s.records.len() as u64 != r.count {
                return refuse(
                    "archive-gap",
                    format!("{}: part {} after {at}", r.key, s.first),
                );
            }
            if s.header != self.packer.header {
                return refuse(
                    "archive-source-mismatch",
                    format!("{}: another header", r.key),
                );
            }
            for raw in s.records.iter().take((from - at) as usize) {
                self.feed_public(at, raw)?;
                at += 1;
            }
        }
        if at != from {
            return refuse(
                "archive-gap",
                format!("the closed objects end at part {at}, before {from}"),
            );
        }
        Ok(())
    }
    /// #12168: from here to [`Archiver::caught_up`] the parts fed are those the world had saved before it started: each
    /// day's index says which times it may not tell of yet, and no open minute is published.
    pub fn catching_up(&mut self) -> R<()> {
        self.shelf.catching_up()
    }
    /// Every part that the world had saved before it started is fed; whether there was any to make again. The open minute
    /// is named first, and only then no day says any more that one may be missing: it may be the first of a new day.
    pub fn caught_up(&mut self) -> R<bool> {
        let was = self.shelf.catching;
        if was {
            self.publish(true)?;
        }
        self.following = live::Following::default();
        self.shelf.caught_up()?;
        Ok(was)
    }
    /// Publish the existing open public window/index without inventing effects or forcing a private packing cut.
    pub fn publish_open(&mut self) -> R<()> {
        // #12168: half made, a minute of the last run would take the place of the whole one.
        self.publish(!self.shelf.catching)
    }
    fn publish(&mut self, open: bool) -> R<()> {
        if open && let Some(bundle) = self.bundler.open_bundle()? {
            self.take_files(bundle.start)?;
            self.shelf.put_open(&bundle)?;
        }
        for (k, v) in self.indexer.clone().finish()? {
            self.put_view(&k, &v)?;
        }
        self.blank_unwritten()?;
        self.shelf.flush()?;
        self.shelf.drop_stale(self.reached, self.bundler.left_out)
    }
    /// The files of large grounds that came to hand with the minute that starts at `from`, before it is put.
    fn take_files(&mut self, from: i64) -> R<()> {
        let to = self.reached.unwrap_or(i64::MAX);
        self.shelf.take_files(self.bundler.files(), from, to)
    }
    /// A view the index wrote: a file the remake has written is not stale.
    fn put_view(&mut self, key: &str, bytes: &[u8]) -> R<()> {
        self.stale.remove(key);
        self.shelf.put_view(key, bytes)
    }
    /// #8870: once the index has written all it holds, each public file a start found whose span the remake has
    /// reached and not written has no rows now, and is blanked as a fork's remake blanks it ([`blank_view`]). One read
    /// for each such file, and a write only where it still says something.
    fn blank_unwritten(&mut self) -> R<()> {
        let Some(reached) = self.reached else {
            return Ok(());
        };
        let passed: Vec<String> = self
            .stale
            .iter()
            .filter(|(_, start)| **start <= reached)
            .map(|(k, _)| k.clone())
            .collect();
        for relative in passed {
            self.stale.remove(&relative);
            let key = format!("{}{relative}", self.shelf.prefix);
            let Some(old) = self.shelf.store.get(&key)? else {
                continue;
            };
            let Some(bytes) = blank_view(&relative, &old.bytes)? else {
                continue;
            };
            if bytes != old.bytes {
                self.shelf.etags.insert(key, old.etag);
                self.shelf.put_view(&relative, &bytes)?;
            }
        }
        Ok(())
    }
    fn feed_public(&mut self, n: u64, bytes: &[u8]) -> R<()> {
        self.following.take(&mut self.shelf)?;
        // The bundler applies the part: its state is the world before it here, and as the part leaves it below.
        let part = Part::read(bytes)?;
        if self.reached.is_none() && n > 0 {
            self.stale.clear();
            // A fork's remake is its open's and this feed's together: its stale bundles stay listed.
            if self.based.is_none() {
                self.shelf.stale.clear();
                self.shelf.kept.all = false;
                self.past.began_late();
            }
        }
        self.past.feed(&part.effects);
        let at = part.effects.iter().map(|e| e.envelope.at).max();
        self.reached = self.reached.max(at).or(Some(i64::MIN));
        self.shelf.reached = self.reached;
        let unseen = self.indexer.unseen(&part.effects, self.bundler.world());
        let bundles = if self.bundler.based.is_some() {
            self.bundler.feed_based(&self.header, n, bytes)?
        } else {
            self.bundler.feed(&self.header, bytes)?
        };
        if let Some(first) = bundles.first() {
            self.take_files(first.start)?;
        }
        for bundle in bundles {
            self.shelf.put(&bundle)?;
        }
        let after = self.bundler.world();
        for (k, v) in self.indexer.feed(&part.effects, &unseen, after)? {
            self.put_view(&k, &v)?;
        }
        Ok(())
    }
    /// Takes record `n` of the log. One already archived has to be the one that is archived (#9833): a log that differs is
    /// refused, `archive-source-mismatch`, never passed over, or the archive would go on from another life of the world.
    pub fn push(&mut self, n: u64, bytes: Vec<u8>) -> R<()> {
        if n < self.packer.next && !self.packer.took(n, &bytes)? {
            return refuse(
                "archive-source-mismatch",
                format!("record {n} is archived with other bytes"),
            );
        }
        if let Some((tree, _)) = &mut self.based {
            if n < self.packer.next {
                return Ok(());
            }
            if n != self.packer.next {
                return refuse("archive-gap", "physical source does not follow");
            }
            if sim::recorder::is_input(&bytes) {
                sim::recorder::read(&bytes)?;
            } else {
                tree.apply(&self.header, &Part::read(&bytes)?)?;
            }
        }
        if !(self.based.is_some() && sim::recorder::is_input(&bytes)) {
            self.feed_public(n, &bytes)?;
        }
        self.packer.push(n, bytes)
    }

    /// The starts of the minutes too large for the public history, and so left out of it, since the last call.
    pub fn left_out(&mut self) -> Vec<i64> {
        std::mem::take(&mut self.bundler.unsaid)
    }

    /// Closes what is open: the object, the window and the day's index.
    pub fn flush(&mut self) -> R<()> {
        self.packer.flush()?;
        self.caught_up()?;
        if let Some(b) = self.bundler.finish()? {
            self.take_files(b.start)?;
            self.shelf.put(&b)?;
        }
        let views = if self.based.is_some() {
            self.indexer.clone().finish()?
        } else {
            self.indexer.finish()?
        };
        for (k, v) in views {
            self.put_view(&k, &v)?;
        }
        self.blank_unwritten()?;
        self.shelf.flush()?;
        // The window open until now is closed and written: a stale one there is stale too.
        let ended = self.reached.map(|r| r.saturating_add(WINDOW));
        self.shelf.drop_stale(ended, self.bundler.left_out)
    }

    pub fn writes(&self) -> Writes {
        let mut w = self.packer.writes;
        w.add(self.shelf.writes);
        w
    }
}

impl<S: Store + Send + 'static> Archiver<S> {
    /// Runs the archiver on its own thread, off the clock thread (rule 1): it is sent each record once durable, and
    /// flushes when the sender is dropped. The handle gives its writes back, or the refusal that stopped it.
    pub fn spawn(mut self) -> (Sender<Record>, JoinHandle<R<Writes>>) {
        let (tx, rx): (Sender<Record>, Receiver<Record>) = channel();
        let h = std::thread::spawn(move || {
            for (n, bytes) in rx {
                self.push(n, bytes)?;
            }
            self.flush()?;
            Ok(self.writes())
        });
        (tx, h)
    }
}

// --- Restore ------------------------------------------------------------------------------------------------------

/// What the store holds for a world: its head, its manifests oldest first and every object, checked.
pub struct Fetched {
    pub head: Head,
    pub manifests: Vec<Manifest>,
    pub segments: Vec<Segment>,
    pub log: Vec<String>,
    pub base: Option<Base>,
}

fn immutable_store<S: Store>(store: &S, key: &str, bytes: &[u8]) -> R<()> {
    match store.put(key, bytes, When::Absent) {
        Ok(_) => Ok(()),
        Err(e) if e.name == "precondition-failed" => match store.get(key)? {
            Some(o) if o.bytes == bytes => Ok(()),
            _ => Err(e),
        },
        Err(e) => Err(e),
    }
}

fn get<S: Store>(store: &S, key: &str) -> R<Vec<u8>> {
    match store.get(key)? {
        Some(o) => Ok(o.bytes),
        None => refuse("archive-missing", key.to_owned()),
    }
}

/// The base `head` names, checked; none for an archive that has none.
pub fn stored_base<S: Store>(store: &S, prefix: &str, head: &Head) -> R<Option<Base>> {
    let Some(hash) = head.base else {
        return Ok(None);
    };
    let bytes = get(
        store,
        &format!("{prefix}archive/base/{}", replica::encode::to_hex(&hash)),
    )?;
    if sha256(&bytes) != hash {
        return refuse("archive-base-hash", "base digest differs");
    }
    let base = Base::stored(&bytes)?;
    let tree = base.tree()?;
    let root = tree.node(tree.root()).ok_or_else(|| Refusal {
        name: "archive-base",
        detail: "root missing".into(),
    })?;
    if root.id() != head.root || *root.kind() != head.kind {
        return refuse("archive-base-mismatch", "head root differs");
    }
    Ok(Some(base))
}

/// The row of each closed object that `head` reaches, of every epoch, the oldest first; no object is read.
pub fn closed_rows<S: Store>(store: &S, head: &Head) -> R<Vec<Row>> {
    let mut rows: Vec<Row> = Vec::new();
    let mut visited = BTreeSet::new();
    let mut next = Some(head.newest.clone()).filter(|k| !k.is_empty());
    while let Some(k) = next {
        if !visited.insert(k.clone()) {
            return refuse("archive-gap", "manifest cycle");
        }
        let m = Manifest::read(&get(store, &k)?)?;
        rows.extend(m.rows.into_iter().rev());
        next = m.previous;
    }
    rows.reverse();
    Ok(rows)
}

/// The closed object of `row`, checked against the SHA-256 the row names and its CRC-32C.
pub fn closed_object<S: Store>(store: &S, row: &Row) -> R<Segment> {
    let bytes = get(store, &row.key)?;
    if sha256(&bytes) != row.sha256 {
        return refuse("archive-hash", row.key.clone());
    }
    Segment::read(&bytes)
}

/// Reads a world's archive from the store alone (rule 5): the head, each manifest back to the first, and each object,
/// checked against the SHA-256 its manifest names and its CRC-32C; records must run on without a gap in each epoch.
pub fn fetch<S: Store>(store: &S, prefix: &str) -> R<Fetched> {
    let mut log = Vec::new();
    let head = Head::read(&get(store, &format!("{prefix}archive/head"))?)?;
    log.push(format!(
        "head: root {}, newest {}",
        replica::world_model::show(head.root),
        head.newest
    ));
    let mut manifests = Vec::new();
    let base = stored_base(store, prefix, &head)?;
    let mut next = (!head.newest.is_empty()).then(|| head.newest.clone());
    let mut visited = std::collections::BTreeSet::new();
    while let Some(k) = next {
        if !visited.insert(k.clone()) {
            return refuse("archive-gap", "manifest cycle");
        }
        let m = Manifest::read(&get(store, &k)?)?;
        next = m.previous.clone();
        manifests.push(m);
    }
    manifests.reverse();
    let mut segments = Vec::new();
    let mut expect: BTreeMap<u64, u64> = BTreeMap::new();
    for m in &manifests {
        for r in &m.rows {
            let bytes = get(store, &r.key)?;
            if sha256(&bytes) != r.sha256 {
                return refuse("archive-hash", r.key.clone());
            }
            let s = Segment::read(&bytes)?;
            if let Some(base) = &base
                && (s.header != base.header || r.epoch != Header::read(&base.header)?.epoch)
            {
                return refuse("archive-base-mismatch", "range header or epoch differs");
            }
            let at = expect
                .entry(r.epoch)
                .or_insert(base.as_ref().map_or(0, |b| b.record));
            if s.first != *at || r.first != s.first || s.records.len() as u64 != r.count {
                return refuse(
                    "archive-gap",
                    format!("{}: records {} after {}", r.key, s.first, *at),
                );
            }
            *at += r.count;
            log.push(format!(
                "object {}: {} records from {}, {} bytes, sha256 {} checked",
                r.key,
                r.count,
                r.first,
                bytes.len(),
                replica::encode::to_hex(&r.sha256)
            ));
            segments.push(s);
        }
    }
    log.push(format!(
        "{} manifests, {} objects, {} records",
        manifests.len(),
        segments.len(),
        segments.iter().map(|s| s.records.len()).sum::<usize>()
    ));
    Ok(Fetched {
        head,
        manifests,
        segments,
        log,
        base,
    })
}

/// The world rebuilt from what was fetched: its root, then every record replayed in order (K5's replay).
pub fn restore(f: &Fetched) -> R<Tree> {
    let mut tree = match &f.base {
        Some(base) => base.tree()?,
        None => Tree::start(f.head.root, f.head.kind.clone()),
    };
    for s in &f.segments {
        if f.base.is_some() {
            for raw in &s.records {
                if sim::recorder::is_input(raw) {
                    sim::recorder::read(raw)?;
                }
            }
        }
        replay(&mut tree, &Header::read(&s.header)?, &s.records, 0)?;
    }
    Ok(tree)
}

/// A tree's state hashes, each audience's, joined (the public one first).
pub fn state_hash(tree: &mut Tree) -> R<String> {
    Ok(tree
        .seal()?
        .hashes()
        .values()
        .map(|h| h.to_string())
        .collect::<Vec<_>>()
        .join(","))
}

/// Bundles made again from what was fetched, as the archiver made them live: told nothing of what is in a thing of a
/// `closed` kind, as the world's archiver keeps it (#8861, #8939).
pub fn rebuild_bundles(f: &Fetched, closed: ClosedKinds) -> R<Vec<Bundle>> {
    rebuild_bundles_with_redactions(f, Redactions::default(), closed)
}
pub fn rebuild_bundles_with_redactions(
    f: &Fetched,
    redactions: Redactions,
    closed: ClosedKinds,
) -> R<Vec<Bundle>> {
    rebuild_bundles_keeping(f, redactions, closed, None)
}
/// [`rebuild_bundles_with_redactions`], told nothing either of the fields `kept` names ([`Bundler::keeping_fields`]).
pub fn rebuild_bundles_keeping(
    f: &Fetched,
    redactions: Redactions,
    closed: ClosedKinds,
    kept: Option<KeptFields>,
) -> R<Vec<Bundle>> {
    let mut b = match &f.base {
        Some(base) => Bundler::from_base_with_redactions(base, redactions)?,
        None => Bundler::new(f.head.root, f.head.kind.clone()),
    }
    .keeping_fields(closed, kept);
    let mut out = Vec::new();
    for s in &f.segments {
        let h = Header::read(&s.header)?;
        for (offset, r) in s.records.iter().enumerate() {
            if f.base.is_some() && sim::recorder::is_input(r) {
                sim::recorder::read(r)?;
                continue;
            }
            out.extend(if f.base.is_some() {
                b.feed_based(&h, s.first + offset as u64, r)?
            } else {
                b.feed(&h, r)?
            });
        }
    }
    out.extend(b.finish()?);
    Ok(out)
}

/// The bundles stored for the days the archive covers: each day index read, each bundle checked against its hash.
pub fn stored_bundles<S: Store>(store: &S, prefix: &str, f: &Fetched) -> R<Vec<Bundle>> {
    let mut out = Vec::new();
    let mut days: Vec<i64> = f.manifests.iter().map(|m| m.day).collect();
    if f.base.is_some() {
        for segment in &f.segments {
            for raw in &segment.records {
                if sim::recorder::is_input(raw) {
                    continue;
                }
                for effect in Part::read(raw)?.effects {
                    days.push(day_of(effect.envelope.at));
                    if let Some(before) = effect.envelope.at.checked_sub(WINDOW - 1) {
                        days.push(day_of(before));
                    }
                }
            }
        }
    }
    days.sort_unstable();
    days.dedup();
    for d in days {
        let Some(ix) = store.get(&format!("{prefix}bundles/{d:08}/index"))? else {
            continue;
        };
        for (_, key, hash) in DayIndex::read(&ix.bytes)?.bundles {
            let b = Bundle::read(&bundle_body(&get(store, &key)?)?)?;
            if b.hash() != hash {
                return refuse("history-hash", key);
            }
            out.push(b);
        }
    }
    Ok(out)
}

// --- Words --------------------------------------------------------------------------------------------------------

/// Where words appear in `v` or its `raw` bytes (rule 4): a reference carrying words beside it (`{21: id, 23: ...}`),
/// or any of `known` (words the world's text store holds) anywhere in the bytes. Empty when there are none.
pub fn words(v: &Value, raw: &[u8], known: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        match v {
            Value::Map(m) => {
                if m.contains_key(&REFERENCE) && m.contains_key(&WORDS) {
                    found.push("a reference with words beside it".to_owned());
                }
                stack.extend(m.values());
            }
            Value::Array(a) => stack.extend(a.iter()),
            _ => {}
        }
    }
    for w in known {
        if raw.windows(w.len()).any(|x| x == w.as_bytes()) {
            found.push(format!("the words {w:?}"));
        }
    }
    found
}

/// Words in an archive object (its inflated body) or a bundle's bytes; see [`words`].
pub fn words_in_object(bytes: &[u8], known: &[&str]) -> R<Vec<String>> {
    let body = Segment::body(bytes)?;
    let mut found = words(&dec(&body)?, &body, known);
    for r in Segment::read(bytes)?.records {
        found.extend(words(&dec(&r)?, &r, known));
    }
    Ok(found)
}

pub fn words_in_bundle(bytes: &[u8], known: &[&str]) -> R<Vec<String>> {
    Ok(words(&dec(bytes)?, bytes, known))
}

// --- Seeking and the event index (V4, #2713) ----------------------------------------------------------------------

/// Where the span of a public index file starts, from its key under a world's prefix (rule 9); none for another key.
fn view_starts(relative: &str) -> Option<i64> {
    let rest = relative.strip_prefix(&format!("history/{PUBLIC}/"))?;
    let n = |s: &str| s.parse::<i64>().ok();
    match rest.split('/').collect::<Vec<_>>().as_slice() {
        ["events", d] => Some(n(d)? * DAY),
        ["events", d, h] => Some(n(d)? * DAY + n(h)? * HOUR),
        ["counts", "day", d] => Some(n(d)? * DAY),
        ["counts", "year", y] => Some(n(y)? * YEAR_DAYS * DAY),
        _ => None,
    }
}

/// A public index file as it reads with no rows: what a remake makes of one it wrote nothing to. None for another key.
fn blank_view(relative: &str, raw: &[u8]) -> R<Option<Vec<u8>>> {
    use replica::history::events::{Counts, EventIndex};
    if relative.starts_with(&format!("history/{PUBLIC}/events/")) {
        let mut index = EventIndex::read(raw)?;
        index.rows.clear();
        index.split.clear();
        Ok(Some(index.to_bytes()?))
    } else if relative.starts_with(&format!("history/{PUBLIC}/counts/")) {
        Ok(Some(Counts::new(Counts::read(raw)?.span).to_bytes()?))
    } else {
        Ok(None)
    }
}

/// The event index and the coarse levels made again from what was fetched, as the archiver made them live: each
/// view's key (under the prefix) and its last bytes.
pub fn rebuild_views(f: &Fetched) -> R<BTreeMap<String, Vec<u8>>> {
    rebuild_views_with_redactions(f, Redactions::default(), ClosedKinds::default())
}
pub fn rebuild_views_with_redactions(
    f: &Fetched,
    redactions: Redactions,
    closed: ClosedKinds,
) -> R<BTreeMap<String, Vec<u8>>> {
    let mut ix = Indexer::new(redactions, closed);
    let mut out = BTreeMap::new();
    let mut state = match &f.base {
        Some(base) => base.tree()?.to_state(),
        None => State::start(f.head.root, f.head.kind.clone()),
    };
    for s in &f.segments {
        let header = Header::read(&s.header)?;
        for r in &s.records {
            if f.base.is_some() && sim::recorder::is_input(r) {
                sim::recorder::read(r)?;
                continue;
            }
            let part = Part::read(r)?;
            let unseen = ix.unseen(&part.effects, &state);
            for e in &part.effects {
                state.apply_entry(&header, e)?;
            }
            out.extend(ix.feed(&part.effects, &unseen, &state)?);
        }
    }
    out.extend(ix.finish()?);
    Ok(out)
}

/// What a seek fetched: the public state at its moment, the bytes and the requests it took.
pub struct Seeked {
    pub state: State,
    pub bytes: u64,
    pub requests: u32,
    /// The keys it read, in order.
    pub keys: Vec<String>,
}

/// The public state at world time `at` (µs), from the store alone and cold: the day's index, then the bundle that
/// holds `at` (the last that starts at or before it), checked by its hash and applied up to `at`. A day with no index
/// (after a still day) or none before `at` sends it to the day before, back to the newest day that has one: a year at
/// most, and never before day 0, the world's first (world time is from its start).
pub fn seek<S: Store>(store: &S, prefix: &str, header: &Header, at: i64) -> R<Seeked> {
    let (mut bytes, mut requests, mut keys) = (0u64, 0u32, Vec::new());
    let day = day_of(at);
    for d in ((day - replica::history::events::YEAR_DAYS).max(0)..=day).rev() {
        requests += 1;
        let k = format!("{prefix}bundles/{d:08}/index");
        let Some(o) = store.get(&k)? else {
            continue;
        };
        keys.push(k);
        bytes += o.bytes.len() as u64;
        let ix = DayIndex::read(&o.bytes)?;
        if !ix.tells_of(at) {
            let still = format!("the start has not made the minute of {at} µs again yet");
            return refuse("history-not-yet", still);
        }
        let Some((_, key, hash)) = replica::history::seek::nearest(&ix, at) else {
            continue;
        };
        let b = get(store, key)?;
        requests += 1;
        bytes += b.len() as u64;
        let b = Bundle::read_named(&bundle_body(&b)?, hash)?;
        return Ok(Seeked {
            state: replica::history::seek::state_at(&b, header, at)?,
            bytes,
            requests,
            keys: [keys, vec![key.clone()]].concat(),
        });
    }
    refuse(
        "history-none",
        format!("no bundle in the year before {at} µs"),
    )
}
