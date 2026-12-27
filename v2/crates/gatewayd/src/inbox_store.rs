//! Bounded private retention. Sending a snapshot never acknowledges it.
use super::{Item, Kind};
use replica::encode::{from_hex, to_hex};
use replica::ids::sha256;
use replica::rules::json::{self, Value as Json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

pub const TTL: i64 = 24 * 60 * 60 * 1000;
/// #9515: how long after the capture last heard the world's counts, sent each second, it is taken to hear still.
const HEARING: i64 = 10_000;
const COUNT: usize = 64;
const BYTES: usize = 64 * 1024;
const GLOBAL_BYTES: usize = 128 * 1024 * 1024;
const REGISTRATIONS: usize = 4096;
const FILE_BYTES: u64 = 128 * 1024;
/// #9515: the file beside the inboxes that says how far each Soul's words were heard ([`Store::reached_json`]): no words
/// and no speaker. Not named as an inbox is, so an older gateway passes it by.
const REACHED: &str = "heard";
/// #9923: what follows the name of an inbox's file that could not be taken and was set aside ([`Store::set_aside`]). Not
/// named as an inbox is, so an older gateway passes it by.
const UNREAD: &str = ".unread";
/// How many ids of words kept lately an inbox holds, by which one that comes again is told.
const SEEN: usize = 256;

#[derive(Clone)]
pub struct Entry {
    generation: String,
    pub hash: [u8; 32],
    pub until: i64,
    items: VecDeque<Json>,
    /// The words it had, kept or read since: each by its id and its moment, that moment, and what it says ([`says`]);
    /// none for one an older gateway noted.
    seen: VecDeque<(String, i64, Option<u64>)>,
    overflow: u64,
    expired: u64,
    acknowledged: (u64, u64),
    snapshots: VecDeque<(String, u64, u64)>,
    /// #9515: whether every word said to the Soul from `since` on was kept here, or was past its lifetime.
    complete: bool,
    since: i64,
    /// Since when the capture has heard everything, when it last did, and when a word last may have been lost. A restart
    /// may have lost one, unless `reached` is known.
    heard_from: Option<i64>,
    heard_at: i64,
    gap_at: Option<i64>,
    /// #9515: whom it hears for and where, and the world's second up to which every word reached this inbox: a capture
    /// begun anew for the same asks from there.
    reached: Option<([u8; 32], u64)>,
}

pub struct Store {
    path: PathBuf,
    /// Private so every change goes through `commit` or `remove`, which keep `total` true.
    entries: BTreeMap<String, Entry>,
    /// Retained item bytes across every recipient, kept as entries change so a put never re-measures them all.
    total: usize,
    /// Each recipient's earliest time a retained word is past its lifetime, kept with `total`, so a put at the global
    /// bound looks only at recipients that hold a stale word instead of every retained word.
    stale_at: BTreeMap<String, i64>,
    /// #7045: while true, a commit changes the entry in memory and leaves its file to the kept-words writer.
    deferring: bool,
    /// #7045: the recipients whose entry changed in memory and is not yet on disk: the kept-words writer writes and
    /// syncs each once for a whole burst ([`Store::put_burst`]), not once a word.
    unwritten: BTreeSet<String>,
    /// #7045: each change's number, and the newest change on disk for each recipient. Files are written under
    /// `disk` alone, one at a time, so the kept-words writer writes outside the store's lock and never puts an older
    /// state over a newer one another write put there.
    changes: u64,
    disk: std::sync::Arc<std::sync::Mutex<Disk>>,
    /// #9515: [`REACHED`] was there and could not be read, whole or in part ([`Store::reached_unread`]).
    reached_unread: bool,
    /// #9923: the files set aside, each with when it goes: no word in it lives longer ([`Store::let_unread_go`]).
    unread: BTreeMap<String, i64>,
    /// #9923: those of them this start set aside, for the log.
    set_aside: Vec<String>,
}

/// What is on disk, changed only while its file is written.
#[derive(Default)]
struct Disk {
    /// The number of the newest change on disk, for each recipient.
    newest: BTreeMap<String, u64>,
    /// #9515: each recipient's line in [`REACHED`].
    reached: BTreeMap<String, Json>,
    /// #9515: the change that removed a recipient, until every [`Reached`] taken before it is written.
    removed: BTreeMap<String, u64>,
}
impl Disk {
    /// Writes [`REACHED`] as `reached` says, whole and synced.
    fn write_reached(&self, folder: &std::path::Path) -> io::Result<()> {
        let souls = Json::Arr(self.reached.values().cloned().collect());
        let raw = Json::object([("version", Json::Int(1)), ("souls", souls)]).to_json();
        write_file(&folder.join(REACHED), &raw)?;
        File::open(folder)?.sync_all()
    }
}

/// #9515: how far each recipient's words were heard, and whether any was lost before, when it was taken
/// ([`Store::reached_now`]): what a gateway started after this one asks the world by.
pub struct Reached {
    path: PathBuf,
    disk: std::sync::Arc<std::sync::Mutex<Disk>>,
    change: u64,
    souls: Vec<(String, Json)>,
}
impl Reached {
    /// Writes it. To be called once every word handed to the store before it was taken is on disk, but those of
    /// `behind`, whose older line stands. A recipient removed since is not written again.
    pub fn write(self, behind: &BTreeSet<String>) -> io::Result<()> {
        let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
        for (grant, line) in self.souls {
            let gone = disk.removed.get(&grant).is_some_and(|at| *at > self.change);
            if !gone && !behind.contains(&grant) {
                disk.reached.insert(grant, line);
            }
        }
        disk.removed.retain(|_, at| *at > self.change);
        disk.write_reached(&self.path)
    }
}

/// #7045: a burst's files, to be written and synced after the store's lock is let go ([`Store::put_burst`]).
pub struct Flush {
    path: PathBuf,
    disk: std::sync::Arc<std::sync::Mutex<Disk>>,
    files: Vec<(String, PathBuf, String, u64)>,
}
impl Flush {
    /// Writes and syncs each file once, unless a newer state is on disk already, then syncs the folder once. The
    /// recipients whose file could not be written.
    pub fn write(self) -> BTreeSet<String> {
        let mut failed = BTreeSet::new();
        for (grant, file, raw, change) in &self.files {
            let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
            if disk
                .newest
                .get(grant)
                .is_some_and(|newest| newest >= change)
            {
                continue;
            }
            if write_file(file, raw).is_ok() {
                disk.newest.insert(grant.clone(), *change);
            } else {
                failed.insert(grant.clone());
            }
        }
        if !self.files.is_empty() && File::open(&self.path).and_then(|d| d.sync_all()).is_err() {
            failed.extend(self.files.into_iter().map(|(g, ..)| g));
        }
        failed
    }
}

/// One file, a recipient's or [`REACHED`], written whole and synced before it replaces the old one.
fn write_file(file: &std::path::Path, raw: &str) -> io::Result<()> {
    let tmp = file.with_extension("pending");
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(raw.as_bytes())?;
    f.sync_all()?;
    fs::rename(tmp, file)
}
fn bad() -> io::Error {
    io::Error::other("inbox-store-unreadable")
}
fn num(v: &Json, k: &str) -> Option<i64> {
    match v.get(k)? {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    }
}
fn text<'a>(v: &'a Json, k: &str) -> Option<&'a str> {
    v.get(k)?.str()
}
fn bytes(e: &Entry) -> usize {
    e.items.iter().map(|v| v.to_json().len()).sum()
}
fn item_json(i: &Item) -> Json {
    let mut fields = vec![
        ("id".into(), Json::s(&i.id)),
        (
            "kind".into(),
            Json::s(match i.kind {
                Kind::Whisper => "whisper",
                Kind::Named => "named",
                Kind::Invitation => "invitation",
            }),
        ),
        (
            "speaker".into(),
            Json::s(&format!(
                "{}.{}",
                to_hex(&i.speaker.scope().0),
                i.speaker.counter()
            )),
        ),
        (
            "words".into(),
            i.words.as_ref().map_or(Json::Null, |s| Json::s(s)),
        ),
        ("saidAt".into(), Json::Int(i.said_at.into())),
        ("untrusted".into(), Json::Bool(true)),
    ];
    if let Some(inv) = &i.invitation {
        fields.push((
            "invitation".into(),
            Json::object([
                (
                    "activity",
                    Json::s(&format!(
                        "{}.{}",
                        to_hex(&inv.activity.scope().0),
                        inv.activity.counter()
                    )),
                ),
                ("kind", Json::s(&inv.kind)),
                ("expiresAt", Json::Int(inv.expires_at.into())),
            ]),
        ));
    }
    Json::Obj(fields)
}
/// #11282: what a word says, in short: its text, and what it invites to.
fn says(i: &Item) -> u64 {
    let i = item_json(i);
    let of = |k| i.get(k).map_or(String::new(), Json::to_json);
    let of = format!("{} {}", of("words"), of("invitation"));
    let hash = sha256(of.as_bytes());
    hash.first_chunk().copied().map_or(0, u64::from_be_bytes)
}
/// #11282: the id of a word that says `says` and has the id and the moment (`own`) of another: no longer than any other
/// id, as its reader's receipt of a longer one is not taken.
fn apart(own: &str, says: u64) -> String {
    let of = format!("{own}-{says:016x}");
    format!("i_{}", to_hex(&sha256(of.as_bytes())))
}
fn stale(i: &Json, now: i64) -> bool {
    num(i, "saidAt")
        .is_none_or(|at| now.saturating_sub(at.min(num(i, "retainedAt").unwrap_or(at))) >= TTL)
}
/// The earliest `now` at which `stale` holds for one of the entry's words (`i64::MAX` when it holds none); exact for
/// every `now` below `i64::MAX`.
fn stale_at(e: &Entry) -> i64 {
    e.items
        .iter()
        .map(|i| match num(i, "saidAt") {
            Some(at) => at
                .min(num(i, "retainedAt").unwrap_or(at))
                .saturating_add(TTL),
            None => i64::MIN,
        })
        .min()
        .unwrap_or(i64::MAX)
}
impl Entry {
    fn expire(&mut self, now: i64) {
        self.items.retain(|i| {
            let expired = stale(i, now);
            if expired {
                self.expired = self.expired.saturating_add(1);
            }
            !expired
        });
        self.seen.retain(|(_, at, _)| now.saturating_sub(*at) < TTL);
    }
    /// #9515: a word may have been lost. That is said for as long as the word would have been kept.
    fn broke(&mut self, now: i64) {
        // Nothing was claimed of one never heard yet.
        if self.heard_from.take().is_some() || self.gap_at.is_some() {
            self.gap_at = Some(now);
        }
        self.complete = false;
    }
    fn json(&self, grant: &str) -> Json {
        Json::object([
            ("version", Json::Int(1)),
            ("generation", Json::s(&self.generation)),
            ("grant", Json::s(grant)),
            ("hash", Json::s(&to_hex(&self.hash))),
            ("until", Json::Int(self.until.into())),
            ("items", Json::Arr(self.items.iter().cloned().collect())),
            (
                "seen",
                Json::Arr(
                    self.seen
                        .iter()
                        .map(|(id, at, _)| Json::Arr(vec![Json::s(id), Json::Int((*at).into())]))
                        .collect(),
                ),
            ),
            // #11282: beside them: an older gateway reads those as they are, and passes over this.
            (
                "seenSays",
                Json::Arr(
                    self.seen
                        .iter()
                        .map(|(_, _, says)| says.map_or(Json::Null, |n| Json::Int(n.into())))
                        .collect(),
                ),
            ),
            ("overflow", Json::Int(self.overflow.into())),
            ("expired", Json::Int(self.expired.into())),
            ("ackOverflow", Json::Int(self.acknowledged.0.into())),
            ("ackExpired", Json::Int(self.acknowledged.1.into())),
            (
                "snapshots",
                Json::Arr(
                    self.snapshots
                        .iter()
                        .map(|(id, o, e)| {
                            Json::Arr(vec![
                                Json::s(id),
                                Json::Int((*o).into()),
                                Json::Int((*e).into()),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("complete", Json::Bool(self.complete)),
            ("since", Json::Int(self.since.into())),
        ])
    }
    fn read(v: &Json) -> Option<Self> {
        if num(v, "version")? != 1 {
            return None;
        }
        let items: VecDeque<_> = v.get("items")?.arr()?.iter().cloned().collect();
        if items.len() > COUNT
            || items
                .iter()
                .any(|v| text(v, "id").is_none() || num(v, "saidAt").is_none())
        {
            return None;
        }
        let mut e = Self {
            generation: text(v, "generation")?.to_owned(),
            hash: from_hex(text(v, "hash")?).ok()?.try_into().ok()?,
            until: num(v, "until")?,
            items,
            seen: VecDeque::new(),
            overflow: num(v, "overflow")?.try_into().ok()?,
            expired: num(v, "expired")?.try_into().ok()?,
            acknowledged: (
                num(v, "ackOverflow")?.try_into().ok()?,
                num(v, "ackExpired")?.try_into().ok()?,
            ),
            snapshots: VecDeque::new(),
            complete: false,
            since: num(v, "since")?,
            heard_from: None,
            heard_at: 0,
            // A restart is a coverage gap even though all durable items remain available, unless it is known up to
            // where the words were heard ([`Store::read_reached`]).
            gap_at: Some(i64::try_from(crate::unix_ms()).unwrap_or(i64::MAX)),
            reached: None,
        };
        for s in v.get("seen")?.arr()? {
            let a = s.arr()?;
            let [Json::Str(id), Json::Int(at)] = a else {
                return None;
            };
            e.seen.push_back((id.clone(), (*at).try_into().ok()?, None));
        }
        let says = v.get("seenSays").and_then(Json::arr);
        for (seen, says) in e.seen.iter_mut().zip(says.unwrap_or_default()) {
            if let Json::Int(n) = says {
                seen.2 = u64::try_from(*n).ok();
            }
        }
        for s in v.get("snapshots")?.arr()? {
            let a = s.arr()?;
            let [Json::Str(id), Json::Int(o), Json::Int(x)] = a else {
                return None;
            };
            e.snapshots
                .push_back((id.clone(), (*o).try_into().ok()?, (*x).try_into().ok()?));
        }
        (bytes(&e) <= BYTES && e.seen.len() <= SEEN && e.snapshots.len() <= 8).then_some(e)
    }
    /// #9923: takes in what an inbox of the same Soul kept before this one: its words that are not here and never were,
    /// by when they were said, and the losses it had not told yet.
    fn take_in(&mut self, before: Entry, now: i64) {
        let new = |i: &Json| {
            let (Some(id), Some(at)) = (text(i, "id"), num(i, "saidAt")) else {
                return false;
            };
            let own = format!("{id}-{at}");
            !self.items.iter().any(|i| text(i, "id") == Some(id))
                && !self.seen.iter().any(|(s, _, says)| {
                    s == id || *s == own || says.is_some_and(|n| *id == apart(s, n))
                })
        };
        let words: Vec<Json> = before.items.into_iter().filter(new).collect();
        self.items.extend(words);
        self.items
            .make_contiguous()
            .sort_by_key(|i| num(i, "saidAt"));
        for (id, at, says) in before.seen {
            let has =
                |(s, _, t): &(String, i64, Option<u64>)| *s == id && (says.is_none() || *t == says);
            if !self.seen.iter().any(has) {
                self.seen.push_back((id, at, says));
            }
        }
        self.seen.make_contiguous().sort_by_key(|(_, at, _)| *at);
        let untold = |all: u64, told: u64| all.saturating_sub(told);
        let (overflow, expired) = before.acknowledged;
        self.overflow += untold(before.overflow, overflow);
        self.expired += untold(before.expired, expired);
        self.until = self.until.max(before.until);
        self.expire(now);
        while self.items.len() > COUNT || bytes(self) > BYTES {
            self.items.pop_front();
            self.overflow += 1;
        }
        while self.seen.len() > SEEN {
            self.seen.pop_front();
        }
    }
}
impl Store {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        let mut s = Self {
            path,
            entries: BTreeMap::new(),
            total: 0,
            stale_at: BTreeMap::new(),
            deferring: false,
            unwritten: BTreeSet::new(),
            changes: 0,
            disk: Default::default(),
            reached_unread: false,
            unread: BTreeMap::new(),
            set_aside: Vec::new(),
        };
        let now = i64::try_from(crate::unix_ms()).unwrap_or(i64::MAX);
        let mut names = Vec::new();
        for f in fs::read_dir(&s.path)? {
            // A name that is no text is none of the store's.
            names.extend(f?.file_name().into_string());
        }
        names.sort();
        // #9923: a file that cannot be taken is set aside and stops nothing: cut, empty, too long, in a form not known,
        // not readable, not named for its Soul, or one there is no room for. Only a folder that fails is an error.
        let (inboxes, rest): (Vec<_>, Vec<_>) =
            names.into_iter().partition(|name| name.ends_with(".json"));
        for name in inboxes {
            match s.read(&name, &name).filter(|(g, e)| s.fits(g, e)) {
                Some((grant, e)) => s.enter(&grant, e),
                None => s.set_aside(name)?,
            }
        }
        // One set aside before is tried again: its owner may be put right, or the build that wrote it be back.
        for name in rest {
            let Some((inbox, _)) = name
                .split_once(UNREAD)
                .filter(|(i, _)| i.ends_with(".json"))
            else {
                continue;
            };
            let goes = s.goes(&name, now);
            let back = s.read(&name, inbox).filter(|_| goes > now);
            let back = back.map(|(grant, before)| {
                let e = match s.entries.get(&grant).cloned() {
                    Some(mut e) => {
                        e.take_in(before, now);
                        e
                    }
                    None => before,
                };
                (grant, e)
            });
            let back = back.filter(|(g, e)| s.fits(g, e));
            // Its words are on disk in the inbox's own file before it goes.
            if back.is_some_and(|(grant, e)| s.commit(&grant, e).is_ok()) {
                let _ = fs::remove_file(s.path.join(&name));
            } else {
                s.unread.insert(name, goes);
            }
        }
        s.let_unread_go(now);
        s.read_reached();
        Ok(s)
    }
    /// #9923: the recipient and the inbox in file `name`, whose own name is `inbox`. None when it cannot be taken.
    fn read(&self, name: &str, inbox: &str) -> Option<(String, Entry)> {
        let mut raw = String::new();
        let file = File::open(self.path.join(name)).ok()?;
        file.take(FILE_BYTES + 1).read_to_string(&mut raw).ok()?;
        let v = json::parse(&raw)
            .ok()
            .filter(|_| raw.len() as u64 <= FILE_BYTES)?;
        let grant = text(&v, "grant")?.to_owned();
        let e = Entry::read(&v)?;
        (self.file(&grant) == self.path.join(inbox)).then_some((grant, e))
    }
    /// Whether the store has room for `e` as the inbox of `grant`.
    fn fits(&self, grant: &str, e: &Entry) -> bool {
        let old = self.entries.get(grant).map(bytes);
        (old.is_some() || self.entries.len() < REGISTRATIONS)
            && self.total.saturating_sub(old.unwrap_or(0)) + bytes(e) <= GLOBAL_BYTES
    }
    /// #9923: puts the inbox file `name` under a name of its own, never over one set aside before.
    fn set_aside(&mut self, name: String) -> io::Result<()> {
        let now = i64::try_from(crate::unix_ms()).unwrap_or(i64::MAX);
        let mut aside = format!("{name}{UNREAD}");
        let mut n = 1;
        while fs::symlink_metadata(self.path.join(&aside)).is_ok() {
            n += 1;
            aside = format!("{name}{UNREAD}.{n}");
        }
        fs::rename(self.path.join(&name), self.path.join(&aside))?;
        File::open(&self.path)?.sync_all()?;
        self.unread.insert(aside.clone(), self.goes(&aside, now));
        self.set_aside.push(aside);
        Ok(())
    }
    /// #9923: when the file `name` set aside goes: once every word in it is past its lifetime, by when it was written.
    fn goes(&self, name: &str, now: i64) -> i64 {
        let written = fs::symlink_metadata(self.path.join(name)).and_then(|m| m.modified());
        let written = written.ok().and_then(|at| {
            let since = at.duration_since(std::time::UNIX_EPOCH).ok()?;
            i64::try_from(since.as_millis()).ok()
        });
        written.map_or(now, |at| at.min(now)).saturating_add(TTL)
    }
    /// #9923: the files this start set aside, by name: neither a Soul nor a word is in it.
    pub fn set_aside_now(&self) -> &[String] {
        &self.set_aside
    }
    /// #9923: removes the files set aside whose words are all past their lifetime. When the next one goes.
    pub fn let_unread_go(&mut self, now: i64) -> Option<i64> {
        let path = &self.path;
        self.unread.retain(|name, goes| {
            let stays = *goes > now;
            if !stays {
                let _ = fs::remove_file(path.join(name));
            }
            stays
        });
        self.unread.values().min().copied()
    }
    /// #9923: the files set aside that were this recipient's inbox.
    fn unread_of(&self, grant: &str) -> Vec<String> {
        let own = format!("{}{UNREAD}", self.name(grant));
        let its = self.unread.keys().filter(|name| name.starts_with(&own));
        its.cloned().collect()
    }
    /// #9515: takes up how far each Soul's words were heard, as the gateway before this one wrote it. Without it, or
    /// for a Soul it does not name, the restart is a gap: nothing here is refused, and a file that cannot be read is no
    /// record.
    fn read_reached(&mut self) {
        let raw = match fs::read(self.path.join(REACHED)) {
            Ok(raw) => raw,
            Err(e) => {
                self.reached_unread = e.kind() != io::ErrorKind::NotFound;
                return;
            }
        };
        let souls = String::from_utf8(raw)
            .ok()
            .and_then(|raw| json::parse(&raw).ok())
            .filter(|v| num(v, "version") == Some(1))
            .and_then(|v| v.get("souls")?.arr().map(<[Json]>::to_vec));
        let Some(souls) = souls else {
            self.reached_unread = true;
            return;
        };
        let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
        let mut past = false;
        for soul in souls {
            let read = || {
                let of: [u8; 32] = from_hex(text(&soul, "of")?).ok()?.try_into().ok()?;
                let second = u64::try_from(num(&soul, "second")?).ok()?;
                let inbox = (text(&soul, "grant")?, text(&soul, "generation")?);
                let heard = (num(&soul, "from")?, num(&soul, "overflow")?);
                Some((inbox, (of, second), heard))
            };
            let Some(((grant, generation), reached, (from, overflow))) = read() else {
                self.reached_unread = true;
                continue;
            };
            // An inbox begun since is another's, though its Soul is the same.
            let known = self.entries.get_mut(grant);
            let Some(e) = known.filter(|e| e.generation == generation) else {
                past = true;
                continue;
            };
            e.reached = Some(reached);
            // Words let go for the bound after the line was written are counted in the inbox's own file: that is a gap
            // the line does not know of, and it stays the one a restart is.
            if u64::try_from(overflow) == Ok(e.overflow) {
                (e.heard_from, e.gap_at) = (Some(from), num(&soul, "gap"));
                // Said to its reader only once the capture has heard everything again ([`HEARING`]).
                if e.gap_at.is_none() {
                    (e.complete, e.since) = (true, from);
                }
            }
            let grant = grant.to_owned();
            disk.reached.insert(grant, soul);
        }
        // Of a Soul removed while an older gateway ran, which knows no such file, nothing stays.
        if past {
            let _ = disk.write_reached(&self.path);
        }
    }
    /// #9515: whether the file that says how far each Soul's words were heard could not be read when the store was
    /// opened: no record, so for the Souls it does not name the restart is a gap.
    pub fn reached_unread(&self) -> bool {
        self.reached_unread
    }
    /// #9515: how far each Soul's words were heard until now, to be written ([`Reached::write`]).
    pub fn reached_now(&self) -> Reached {
        let souls = self.entries.iter().filter_map(|(grant, e)| {
            let ((of, second), from) = (e.reached?, e.heard_from?);
            let mut soul = vec![
                ("grant".into(), Json::s(grant)),
                ("generation".into(), Json::s(&e.generation)),
                ("of".into(), Json::s(&to_hex(&of))),
                ("second".into(), Json::Int(second.into())),
                ("from".into(), Json::Int(from.into())),
                ("overflow".into(), Json::Int(e.overflow.into())),
            ];
            soul.extend(e.gap_at.map(|at| ("gap".into(), Json::Int(at.into()))));
            Some((grant.clone(), Json::Obj(soul)))
        });
        Reached {
            path: self.path.clone(),
            disk: self.disk.clone(),
            change: self.changes,
            souls: souls.collect(),
        }
    }
    /// #9515: every word said to this recipient up to second `second` has reached the store, or its writer. `of`: whom it
    /// is heard for and in which world.
    pub fn reached(&mut self, grant: &str, of: &[u8; 32], second: u64) {
        if let Some(e) = self.entries.get_mut(grant) {
            e.reached = Some((*of, second));
        }
    }
    /// #9515: the second a capture begun now for `of` asks its world from, and whether that is all the inbox missed:
    /// not when a word since then may be past its lifetime, nor when more came than the inbox can tell for kept
    /// ([`SEEN`]); it asks only for what is surely one of them or new. None when it was never heard, or for another.
    pub fn resume(&self, grant: &str, of: &[u8; 32], now: i64) -> Option<(u64, bool)> {
        let e = self.entries.get(grant)?;
        let (_, second) = e.reached.filter(|(heard, _)| heard == of)?;
        let lives = now.saturating_sub(TTL);
        let told = match e.seen.front() {
            Some((_, at, _)) if e.seen.len() >= SEEN => lives.max(*at),
            _ => lives,
        };
        let told = u64::try_from(told.div_euclid(1_000) + 1).unwrap_or(0);
        Some((second.max(told), second >= told))
    }
    fn name(&self, grant: &str) -> String {
        format!("{}.json", to_hex(&sha256(grant.as_bytes())))
    }
    fn file(&self, grant: &str) -> PathBuf {
        self.path.join(self.name(grant))
    }
    pub fn entries(&self) -> &BTreeMap<String, Entry> {
        &self.entries
    }
    fn commit(&mut self, grant: &str, e: Entry) -> io::Result<()> {
        let raw = e.json(grant).to_json();
        if raw.len() as u64 > FILE_BYTES {
            return Err(bad());
        }
        if self.deferring {
            self.unwritten.insert(grant.into());
        } else {
            self.changes += 1;
            let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
            write_file(&self.file(grant), &raw)?;
            disk.newest.insert(grant.into(), self.changes);
            drop(disk);
            File::open(&self.path)?.sync_all()?;
            // Its newest state is on disk now, burst words and all.
            self.unwritten.remove(grant);
        }
        self.enter(grant, e);
        Ok(())
    }
    /// `e` as the inbox of `grant`, in memory.
    fn enter(&mut self, grant: &str, e: Entry) {
        let old = self.entries.get(grant).map_or(0, bytes);
        self.total = self.total.saturating_sub(old) + bytes(&e);
        self.stale_at.insert(grant.into(), stale_at(&e));
        self.entries.insert(grant.into(), e);
    }
    /// #7045: keeps a burst of words, `(recipient, word)`, as [`Store::put`] keeps each, and gives back the file of
    /// every recipient whose entry is not on disk yet, to write once each ([`Flush::write`], a group commit) after
    /// this store's lock is let go. Whether each word was kept, in order.
    ///
    /// Until the flush, a kept word is in memory only. A file the flush could not write is handed back
    /// ([`Store::unwritten`]) and written again with the next burst; its words are counted as gaps meanwhile.
    pub fn put_burst(
        &mut self,
        words: Vec<(String, Item)>,
        now: i64,
    ) -> (Vec<(String, bool)>, Flush) {
        self.deferring = true;
        let kept = words
            .into_iter()
            .map(|(grant, item)| {
                let ok = self.put(&grant, item, now).is_ok();
                (grant, ok)
            })
            .collect();
        self.deferring = false;
        let mut files = Vec::new();
        for grant in std::mem::take(&mut self.unwritten) {
            if let Some(e) = self.entries.get(&grant) {
                self.changes += 1;
                files.push((
                    grant.clone(),
                    self.file(&grant),
                    e.json(&grant).to_json(),
                    self.changes,
                ));
            }
        }
        let flush = Flush {
            path: self.path.clone(),
            disk: self.disk.clone(),
            files,
        };
        (kept, flush)
    }
    /// #7045: recipients whose file a flush could not write: written again with the next burst.
    pub fn unwritten(&mut self, grants: impl IntoIterator<Item = String>) {
        let known: Vec<String> = grants
            .into_iter()
            .filter(|g| self.entries.contains_key(g))
            .collect();
        self.unwritten.extend(known);
    }
    /// #7045: whether an entry changed in memory waits for the kept-words writer.
    pub fn waits_for_writer(&self) -> bool {
        !self.unwritten.is_empty()
    }
    pub fn register(&mut self, grant: &str, hash: [u8; 32], now: i64) -> io::Result<()> {
        let old = self.entries.get(grant).filter(|e| e.until > now).cloned();
        if old.is_none() && !self.entries.contains_key(grant) && self.entries.len() >= REGISTRATIONS
        {
            return Err(io::Error::other("inbox-registration-full"));
        }
        let mut generation = [0u8; 16];
        getrandom::fill(&mut generation).map_err(io::Error::other)?;
        let mut e = old.unwrap_or(Entry {
            generation: to_hex(&generation),
            hash,
            until: now + TTL,
            items: VecDeque::new(),
            seen: VecDeque::new(),
            overflow: 0,
            expired: 0,
            acknowledged: (0, 0),
            snapshots: VecDeque::new(),
            complete: false,
            since: now,
            heard_from: None,
            heard_at: 0,
            // #9923: what its inbox held is in a file nobody could read: a word may be lost.
            gap_at: (!self.unread_of(grant).is_empty()).then_some(now),
            reached: None,
        });
        // Retention belongs to the authenticated recipient, not one device token.
        e.hash = hash;
        e.until = now.saturating_add(TTL);
        e.expire(now);
        self.commit(grant, e)
    }
    pub fn remove(&mut self, grant: &str) -> io::Result<()> {
        self.changes += 1;
        self.unwritten.remove(grant);
        let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
        disk.newest.insert(grant.into(), self.changes);
        // #9923: nor what was set aside of its words.
        for name in self.unread_of(grant) {
            match fs::remove_file(self.path.join(&name)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {}
                _ => drop(self.unread.remove(&name)),
            }
        }
        let removed = fs::remove_file(self.file(grant));
        // #9515: nor how far its words were heard: now, and not by what was taken before.
        disk.removed.insert(grant.into(), self.changes);
        let heard = match disk.reached.remove(grant) {
            Some(_) => disk.write_reached(&self.path),
            None => Ok(()),
        };
        drop(disk);
        match removed {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        File::open(&self.path)?.sync_all()?;
        if let Some(e) = self.entries.remove(grant) {
            self.total = self.total.saturating_sub(bytes(&e));
        }
        self.stale_at.remove(grant);
        heard
    }
    /// A word said to this recipient may have been lost. Whether that is news to its reader. Nothing is written: what
    /// is read back from the disk is never complete.
    pub fn gap(&mut self, grant: &str, now: i64) -> bool {
        self.entries.get_mut(grant).is_some_and(|e| {
            let was = e.complete;
            e.broke(now);
            was
        })
    }
    /// #9515: the capture is behind: words said to this recipient may still be on their way. Its inbox does not say that
    /// it is complete until everything is heard again.
    pub fn behind(&mut self, grant: &str) {
        if let Some(e) = self.entries.get_mut(grant) {
            e.heard_at = i64::MIN;
        }
    }
    /// #9515: the capture has every word said to this recipient until now. Whether its inbox is complete only from now
    /// on: once a lost word would no longer be kept either, from when the capture has heard everything. The file is
    /// left to the kept-words writer ([`Store::waits_for_writer`]).
    pub fn heard(&mut self, grant: &str, now: i64) -> io::Result<bool> {
        let Some(e) = self.entries.get_mut(grant) else {
            return Ok(false);
        };
        e.heard_at = now;
        let from = *e.heard_from.get_or_insert(now);
        if e.complete || e.gap_at.is_some_and(|at| now.saturating_sub(at) < TTL) {
            return Ok(false);
        }
        (e.complete, e.since, e.gap_at) = (true, from, None);
        let e = e.clone();
        self.deferring = true;
        let committed = self.commit(grant, e);
        self.deferring = false;
        committed.map(|()| true)
    }
    /// #7104: `n` words addressed to this recipient were let go before their ownership could be proven. They are
    /// counted as overflow, the loss the client reads and is woken by. The file is left to the kept-words writer
    /// ([`Store::waits_for_writer`]): the capture never syncs a file under this store's lock.
    pub fn let_go(&mut self, grant: &str, n: u64, now: i64) -> io::Result<()> {
        let Some(mut e) = self.entries.get(grant).cloned() else {
            return Ok(());
        };
        e.broke(now);
        e.overflow = e.overflow.saturating_add(n);
        self.deferring = true;
        let committed = self.commit(grant, e);
        self.deferring = false;
        committed
    }
    pub fn put(&mut self, grant: &str, mut item: Item, now: i64) -> io::Result<()> {
        let Some(mut e) = self.entries.get(grant).cloned() else {
            return Ok(());
        };
        e.expire(now);
        // #9515: a world back from an older state counts on from there, so a word of it can have the id of one said
        // before. A word that comes again was said when it was, so each is noted by its id and that time; one said at
        // another time, later or by a clock set back, is another word, under an id of its own. An older gateway noted
        // the id alone, and when the word was kept, which is no earlier than when it was said.
        //
        // #11282: nor is the time enough. A world that starts runs the ticks it owes at their own past times, so a word
        // it takes in one of them can have the id and the time of one said before the world went back. Told apart by
        // what they say.
        let own = format!("{}-{}", item.id, item.said_at);
        let says = says(&item);
        let (mut back, mut same_time) = (false, false);
        for (id, at, said) in &e.seen {
            let Some(rest) = id.strip_prefix(item.id.as_str()) else {
                continue;
            };
            let again = *id == own && said.is_none_or(|said| said == says);
            if again || rest.is_empty() && item.said_at <= *at {
                return Ok(());
            }
            back |= rest.is_empty() || rest.starts_with('-');
            same_time |= *id == own;
        }
        e.seen.push_back((own.clone(), item.said_at, Some(says)));
        if back {
            // What the world said between the older state and its end may never have come here.
            item.id = if same_time { apart(&own, says) } else { own };
            e.broke(now);
        }
        while e.seen.len() > SEEN {
            e.seen.pop_front();
        }
        let mut i = item_json(&item);
        if let Json::Obj(v) = &mut i {
            v.push(("retainedAt".into(), Json::Int(now.into())));
        }
        let size = i.to_json().len();
        let overflow = e.overflow;
        if now.saturating_sub(item.said_at) >= TTL {
            e.expired = e.expired.saturating_add(1);
        } else if item.words.as_ref().is_some_and(|w| w.len() > 4096) || size > BYTES {
            e.overflow = e.overflow.saturating_add(1);
        } else {
            e.items.push_back(i);
            while e.items.len() > COUNT || bytes(&e) > BYTES {
                e.items.pop_front();
                e.overflow = e.overflow.saturating_add(1);
            }
            // The global bound keeps the newest words: the oldest retained word in the gateway is removed and
            // counted as overflow for its own recipient (the contract on #5751).
            let own = self.entries.get(grant).map_or(0, bytes);
            if self.total.saturating_sub(own) + bytes(&e) > GLOBAL_BYTES {
                // A word already past its lifetime is lost to expiry, never counted as overflow.
                let old: Vec<String> = self
                    .stale_at
                    .iter()
                    .filter(|(g, at)| g.as_str() != grant && **at <= now)
                    .map(|(g, _)| g.clone())
                    .collect();
                for other in old {
                    let mut x = self.entries[&other].clone();
                    x.expire(now);
                    self.commit(&other, x)?;
                }
            }
            let at = |i: &Json| num(i, "retainedAt").or_else(|| num(i, "saidAt"));
            while self.total.saturating_sub(own) + bytes(&e) > GLOBAL_BYTES {
                let oldest = self
                    .entries
                    .iter()
                    .filter(|(g, _)| g.as_str() != grant)
                    .filter_map(|(g, x)| x.items.front().map(|i| (at(i), g)))
                    .min()
                    .map(|(when, g)| (when, g.clone()));
                match oldest {
                    Some((when, other)) if e.items.front().is_none_or(|i| when <= at(i)) => {
                        let mut x = self.entries[&other].clone();
                        x.items.pop_front();
                        x.overflow = x.overflow.saturating_add(1);
                        x.broke(now);
                        self.commit(&other, x)?;
                    }
                    _ => {
                        if e.items.pop_front().is_none() {
                            break;
                        }
                        e.overflow = e.overflow.saturating_add(1);
                    }
                }
            }
        }
        if e.overflow != overflow {
            e.broke(now);
        }
        self.commit(grant, e)
    }
    pub fn frame(&mut self, grant: &str, now: i64) -> io::Result<Json> {
        let Some(mut e) = self.entries.get(grant).cloned() else {
            return Err(io::Error::other("inbox-not-registered"));
        };
        let (items, seen) = (e.items.len(), e.seen.len());
        e.expire(now);
        let mut changed = e.items.len() != items || e.seen.len() != seen;
        let loss = format!(
            "l_{}",
            to_hex(&sha256(
                format!(
                    "{grant}:{}:{}:{}:{}:{}",
                    e.generation, e.overflow, e.expired, e.acknowledged.0, e.acknowledged.1
                )
                .as_bytes()
            ))
        );
        if !e.snapshots.iter().any(|(id, _, _)| id == &loss) {
            changed = true;
            e.snapshots.push_back((loss.clone(), e.overflow, e.expired));
            while e.snapshots.len() > 8 {
                e.snapshots.pop_front();
            }
        }
        let items = e
            .items
            .iter()
            .cloned()
            .map(|mut i| {
                let age = now.saturating_sub(num(&i, "saidAt").unwrap_or(now)).max(0);
                if let Json::Obj(v) = &mut i {
                    v.retain(|(k, _)| k != "retainedAt");
                    v.push(("ageMs".into(), Json::Int(age.into())));
                }
                i
            })
            .collect();
        let frame = Json::object([(
            "inbox",
            Json::object([
                ("version", Json::Int(1)),
                ("items", Json::Arr(items)),
                ("lossId", Json::s(&loss)),
                (
                    "losses",
                    Json::object([
                        (
                            "overflow",
                            Json::Int(e.overflow.saturating_sub(e.acknowledged.0).into()),
                        ),
                        (
                            "expired",
                            Json::Int(e.expired.saturating_sub(e.acknowledged.1).into()),
                        ),
                    ]),
                ),
                (
                    "coverage",
                    Json::object([
                        // Not while nothing is heard: the world's link may be down.
                        (
                            "complete",
                            Json::Bool(e.complete && now.saturating_sub(e.heard_at) < HEARING),
                        ),
                        ("since", Json::Int(e.since.into())),
                    ]),
                ),
            ]),
        )]);
        // #7045: a read that changed nothing touches no disk; one that did leaves its file to the kept-words writer
        // ([`Store::waits_for_writer`]), so a socket reading its inbox never syncs under this store's lock.
        if changed {
            self.deferring = true;
            let committed = self.commit(grant, e);
            self.deferring = false;
            committed?;
        }
        Ok(frame)
    }
    pub fn ack(&mut self, grant: &str, ids: &[String], loss: Option<&str>) -> io::Result<()> {
        let Some(mut e) = self.entries.get(grant).cloned() else {
            return Ok(());
        };
        e.items
            .retain(|i| text(i, "id").is_none_or(|id| !ids.iter().any(|x| x == id)));
        if let Some((_, o, x)) = e
            .snapshots
            .iter()
            .find(|(id, _, _)| Some(id.as_str()) == loss)
        {
            e.acknowledged.0 = e.acknowledged.0.max(*o);
            e.acknowledged.1 = e.acknowledged.1.max(*x);
        }
        self.commit(grant, e)
    }
    #[cfg(test)]
    fn items(&self, grant: &str) -> usize {
        self.kept(grant)
    }
    /// How many words wait for this recipient: what its bell announces, never the words.
    pub fn kept(&self, grant: &str) -> usize {
        self.entries.get(grant).map_or(0, |e| e.items.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::{Item, Kind};
    use replica::ids::{Id, Scope};
    fn item(n: u64, at: i64) -> Item {
        Item {
            id: format!("i_{n}"),
            kind: Kind::Whisper,
            speaker: Id::new(Scope([3; 16]), 1).unwrap(),
            words: Some("untrusted words".into()),
            said_at: at,
            invitation: None,
        }
    }
    fn burst_dir(name: &str) -> PathBuf {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-7045-store")
            .join(name);
        let _ = fs::remove_dir_all(&path);
        path
    }
    fn burst(words: &[(&str, u64)]) -> Vec<(String, Item)> {
        words
            .iter()
            .map(|(g, n)| ((*g).into(), item(*n, 1000)))
            .collect()
    }
    /// #9515: an inbox says that it is complete, and from when, once everything said is heard; not while nothing is, and
    /// not for as long as a word that may have been lost would have been kept.
    #[test]
    fn i9515_an_inbox_is_complete_until_a_word_may_be_lost() {
        let path = burst_dir("complete");
        let mut s = Store::open(path.clone()).unwrap();
        let coverage = |s: &mut Store, now: i64| {
            let f = s.frame("a", now).unwrap();
            let c = f.get("inbox").unwrap().get("coverage").unwrap().clone();
            let whole = c.get("complete") == Some(&Json::Bool(true));
            (whole, num(&c, "since").unwrap())
        };
        s.register("a", [1; 32], 1_000).unwrap();
        s.gap("a", 1_500);
        assert_eq!(coverage(&mut s, 1_500), (false, 1_000), "nothing heard yet");
        assert!(s.heard("a", 2_000).unwrap());
        assert!(!s.heard("a", 3_000).unwrap(), "no news");
        assert_eq!(coverage(&mut s, 3_000), (true, 2_000));
        assert_eq!(coverage(&mut s, 3_000 + HEARING), (false, 2_000));
        // Behind for a while, and caught up: nothing was lost.
        s.behind("a");
        assert_eq!(coverage(&mut s, 3_000), (false, 2_000));
        assert!(!s.heard("a", 3_500).unwrap());
        assert_eq!(coverage(&mut s, 3_500), (true, 2_000));
        // A word may be lost: said for a day, though everything is heard again.
        assert!(s.gap("a", 4_000));
        assert!(!s.gap("a", 5_000));
        assert!(!s.heard("a", 6_000).unwrap());
        assert_eq!(coverage(&mut s, 6_000), (false, 2_000));
        let day = 5_000 + TTL;
        assert!(!s.heard("a", day - 1).unwrap());
        assert!(s.heard("a", day).unwrap());
        assert_eq!(coverage(&mut s, day), (true, 6_000));
        // Words let go unproven, and words past the inbox's own bound, are lost.
        s.let_go("a", 1, day).unwrap();
        assert!(!coverage(&mut s, day).0);
        let later = day + TTL;
        assert!(s.heard("a", later).unwrap());
        for n in 0..COUNT as u64 {
            s.put("a", item(n, later), later).unwrap();
        }
        assert!(coverage(&mut s, later).0);
        s.put("a", item(1_000, later), later).unwrap();
        assert!(!coverage(&mut s, later).0);
        // What was said while the gateway was stopped is not known.
        let now = i64::try_from(crate::unix_ms()).unwrap();
        s.register("a", [1; 32], now).unwrap();
        s.heard("a", now).unwrap();
        assert!(coverage(&mut s, now).0);
        s.register("a", [1; 32], now).unwrap();
        drop(s);
        let mut s = Store::open(path).unwrap();
        s.register("a", [1; 32], now).unwrap();
        s.heard("a", now + 1).unwrap();
        assert!(!coverage(&mut s, now + 1).0);
    }
    /// #9515: how far each Soul's words were heard outlives the store, by itself: a restart is no gap for a Soul it names,
    /// one before it stays, and its reader is told so only once everything is heard again.
    #[test]
    fn i9515_a_restart_is_no_gap_when_it_is_known_how_far_words_were_heard() {
        let path = burst_dir("reached");
        let (world, other) = (sha256(b"world"), sha256(b"other"));
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let second = u64::try_from(now / 1_000).unwrap();
        let none = BTreeSet::new;
        let complete = |s: &mut Store, grant: &str, at: i64| {
            let f = s.frame(grant, at).unwrap();
            let c = f.get("inbox").unwrap().get("coverage").unwrap().clone();
            c.get("complete") == Some(&Json::Bool(true))
        };
        let mut s = Store::open(path.clone()).unwrap();
        assert!(!s.reached_unread(), "a first start has no such file");
        for grant in ["a", "b", "c"] {
            s.register(grant, [1; 32], now).unwrap();
            s.reached(grant, &world, second);
            s.heard(grant, now).unwrap();
        }
        // "b" lost a word before; the words of "c" could not be written.
        s.gap("b", now);
        s.heard("b", now + 1).unwrap();
        s.reached_now()
            .write(&BTreeSet::from(["c".into()]))
            .unwrap();
        let raw = fs::read_to_string(path.join(REACHED)).unwrap();
        assert!(!raw.contains("untrusted words"));
        drop(s);

        let mut s = Store::open(path.clone()).unwrap();
        assert!(!s.reached_unread());
        assert_eq!(s.resume("a", &world, now), Some((second, true)));
        assert_eq!(s.resume("a", &other, now), None, "heard for another");
        assert_eq!(s.resume("c", &world, now), None);
        assert!(!complete(&mut s, "a", now), "not before it heard again");
        for grant in ["a", "b", "c"] {
            s.heard(grant, now + 2).unwrap();
        }
        assert!(complete(&mut s, "a", now + 2));
        assert!(!complete(&mut s, "b", now + 2), "an older gap stays");
        assert!(!complete(&mut s, "c", now + 2), "no record is a gap");

        // A day later a word of that second is past its lifetime: asked from where they are not, and not all.
        let (from, whole) = s.resume("a", &world, now + TTL + 5_000).unwrap();
        assert!(from > second && !whole);
        // More words than the inbox can tell for kept: none it had is asked for again.
        for n in 0..=SEEN as u64 {
            let at = now + 10_000 + i64::try_from(n).unwrap();
            s.put("a", item(n, at), at).unwrap();
        }
        let (from, whole) = s.resume("a", &world, now + 20_000).unwrap();
        assert!(from > second && !whole);

        // A Soul removed is gone from it at once, and what was taken before does not bring it back.
        let before = s.reached_now();
        s.remove("a").unwrap();
        let named = |grant: &str| {
            let raw = fs::read_to_string(path.join(REACHED)).unwrap();
            raw.contains(&format!("\"grant\":\"{grant}\""))
        };
        assert!(!named("a") && named("b"));
        before.write(&none()).unwrap();
        assert!(!named("a") && named("b"));
        // Its Soul's next inbox begins anew, also when an older gateway removed the first and left the line.
        let left = fs::read(path.join(REACHED)).unwrap();
        s.remove("b").unwrap();
        s.register("b", [1; 32], now).unwrap();
        fs::write(path.join(REACHED), left).unwrap();
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        assert_eq!(s.resume("b", &world, now), None);
        assert!(!named("b"));
    }
    /// #9515: words let go for the bound after it was written how far words were heard, and before the gateway ended: the
    /// next one does not say that the inbox is complete, for a day, and still asks from where the last one had heard to.
    #[test]
    fn i9515_a_word_let_go_just_before_a_restart_is_a_gap_after_it() {
        let path = burst_dir("overflow");
        let of = sha256(b"world");
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let second = u64::try_from(now / 1_000).unwrap();
        let complete = |s: &mut Store, grant: &str, at: i64| {
            s.heard(grant, at).unwrap();
            let f = s.frame(grant, at).unwrap();
            let c = f.get("inbox").unwrap().get("coverage").unwrap().clone();
            c.get("complete") == Some(&Json::Bool(true))
        };
        let mut s = Store::open(path.clone()).unwrap();
        for grant in ["a", "b"] {
            s.register(grant, [1; 32], now).unwrap();
            s.reached(grant, &of, second);
            assert!(complete(&mut s, grant, now));
        }
        s.reached_now().write(&BTreeSet::new()).unwrap();
        for (grant, words) in [("a", COUNT + 1), ("b", COUNT)] {
            for n in 0..words as u64 {
                s.put(grant, item(n, now), now).unwrap();
            }
        }
        assert!(!complete(&mut s, "a", now) && complete(&mut s, "b", now));
        drop(s);
        let mut s = Store::open(path.clone()).unwrap();
        for grant in ["a", "b"] {
            assert_eq!(s.resume(grant, &of, now), Some((second, true)));
        }
        assert!(!complete(&mut s, "a", now + 1), "a word was let go");
        assert!(complete(&mut s, "b", now + 1), "none was");
        assert!(!complete(&mut s, "a", now + TTL / 2));
        // Written again with the count and the gap, it is the same after one more restart.
        s.reached_now().write(&BTreeSet::new()).unwrap();
        drop(s);
        let mut s = Store::open(path).unwrap();
        assert!(!complete(&mut s, "a", now + 2));
        assert!(complete(&mut s, "b", now + 2));
    }
    /// #9515: a world back from an older state gives a new word the id of an old one. Both are kept, each once, also when
    /// the old one was read or waited so long for its proof that the new one was said meanwhile, whichever clock is ahead,
    /// and when the clock was set back; and the inbox says that words may be missing.
    #[test]
    fn i9515_another_word_under_an_id_had_before_is_kept() {
        let mut s = Store::open(burst_dir("same-id")).unwrap();
        s.register("a", [1; 32], 1_000).unwrap();
        s.put("a", item(5, 1_000), 1_050).unwrap();
        s.put("a", item(5, 1_000), 1_060).unwrap();
        assert_eq!(s.kept("a"), 1, "it came again");
        s.ack("a", &["i_5".into()], None).unwrap();
        s.put("a", item(5, 1_000), 1_070).unwrap();
        assert_eq!(s.kept("a"), 0, "read, and it came again");
        // Another id that begins with this one's is no word of its own.
        s.put("a", item(50, 1_000), 1_071).unwrap();
        s.ack("a", &["i_50".into()], None).unwrap();
        s.heard("a", 1_080).unwrap();
        assert!(s.entries["a"].complete, "nothing was lost");
        for at in [9_050, 9_060] {
            s.put("a", item(5, 9_000), at).unwrap();
            assert_eq!(s.kept("a"), 1, "another word, once");
        }
        s.put("a", item(5, 1_000), 9_070).unwrap();
        assert_eq!(s.kept("a"), 1, "the first, still read");
        // Said before the world went back, and proven only after the new one was said.
        s.put("a", item(7, 9_010), 9_095).unwrap();
        s.put("a", item(7, 9_080), 9_096).unwrap();
        s.put("a", item(7, 9_080), 9_097).unwrap();
        assert_eq!(s.kept("a"), 3, "both, each once");
        assert!(!s.entries["a"].complete, "its world went back");
        // The world's clock is ahead of the gateway's.
        for at in [9_100, 9_200] {
            s.put("a", item(6, 14_000), at).unwrap();
            assert_eq!(s.kept("a"), 4);
        }
        // Its clock was set back: said before the one that has its id, and yet another.
        for at in [9_300, 9_400] {
            s.put("a", item(6, 9_250), at).unwrap();
            assert_eq!(s.kept("a"), 5);
        }
        // What an older gateway noted: the id alone, and when it was kept.
        let mut e = s.entries["a"].clone();
        e.seen.push_back(("i_8".into(), 9_510, None));
        s.commit("a", e).unwrap();
        s.put("a", item(8, 9_500), 9_520).unwrap();
        assert_eq!(s.kept("a"), 5, "it came again");
        for at in [9_530, 9_540] {
            s.put("a", item(8, 9_525), at).unwrap();
            assert_eq!(s.kept("a"), 6, "another, once");
        }
    }
    /// #11282: a world back from an older state runs the ticks it owes at their past times, so a new word can have the id
    /// and the very time of an old one. It is kept, once, under an id of its own, whether the old one waits or was read,
    /// and after a restart; the inbox says that words may be missing. An older gateway noted no more than id and time:
    /// what has those is the word it noted.
    #[test]
    fn i11282_another_word_of_the_same_id_and_time_is_kept() {
        let path = burst_dir("same-id-and-time");
        let now = i64::try_from(crate::unix_ms()).unwrap();
        // As long as a real one.
        let id = format!("i_{}", "5".repeat(64));
        let says = |words: &str| Item {
            id: id.clone(),
            words: Some(words.into()),
            ..item(5, now)
        };
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], now).unwrap();
        s.put("a", says("said before it went back"), now).unwrap();
        s.heard("a", now).unwrap();
        assert!(s.entries["a"].complete, "nothing was lost");
        for _ in 0..2 {
            s.put("a", says("said as it started"), now).unwrap();
            assert_eq!(s.kept("a"), 2, "another word, once");
        }
        assert!(!s.entries["a"].complete, "its world went back");
        let (ids, _) = holds(&mut s, "a", now);
        assert_eq!(ids[0], id);
        assert_ne!(ids[1], id);
        assert!(ids[1].len() <= 80, "a receipt of it is taken: {ids:?}");
        s.ack("a", &ids[..1], None).unwrap();
        assert_eq!(holds(&mut s, "a", now).0, ids[1..], "only the one read");
        s.put("a", says("a third"), now).unwrap();
        assert_eq!(s.kept("a"), 2, "and yet another");
        let again = |s: &mut Store| {
            for words in ["said before it went back", "said as it started", "a third"] {
                s.put("a", says(words), now + 1).unwrap();
            }
            s.kept("a")
        };
        assert_eq!(again(&mut s), 2, "each came again");
        drop(s);
        let mut s = Store::open(path.clone()).unwrap();
        assert_eq!(again(&mut s), 2, "each came again after a restart");
        s.put("a", says("said after it"), now).unwrap();
        assert_eq!(s.kept("a"), 3, "what they said is still known");
        drop(s);
        // As an older gateway leaves the file.
        let file = fs::read_dir(&path)
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|f| f.extension().is_some_and(|e| e == "json"))
            .unwrap();
        let mut v = json::parse(&fs::read_to_string(&file).unwrap()).unwrap();
        let Json::Obj(fields) = &mut v else {
            panic!("an inbox")
        };
        let had = fields.len();
        fields.retain(|(k, _)| k != "seenSays");
        assert_eq!(fields.len() + 1, had);
        fs::write(&file, v.to_json()).unwrap();
        let mut s = Store::open(path).unwrap();
        assert_eq!(s.kept("a"), 3, "it is read");
        assert_eq!(again(&mut s), 3, "nothing comes twice");
    }
    /// #9515: a file that says how far words were heard and cannot be read, whole or in part, is no record: the store
    /// opens, every inbox keeps its words, and the restart is a gap for each Soul it does not name.
    #[test]
    fn i9515_a_damaged_record_of_what_was_heard_is_no_record() {
        let path = burst_dir("damaged");
        let world = sha256(b"world");
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], now).unwrap();
        s.put("a", item(1, now), now).unwrap();
        s.reached("a", &world, 7);
        s.heard("a", now).unwrap();
        s.reached_now().write(&BTreeSet::new()).unwrap();
        drop(s);
        let good = fs::read(path.join(REACHED)).unwrap();
        let line = good.iter().filter(|b| **b == b'{').count();
        assert_eq!(line, 2, "one Soul's line");
        let second = String::from_utf8(good.clone())
            .unwrap()
            .replace("\"second\":7", "\"second\":-7");
        let version = String::from_utf8(good.clone())
            .unwrap()
            .replace("\"version\":1", "\"version\":9");
        for bad in [
            good[..good.len() / 2].to_vec(),
            Vec::new(),
            vec![0xff; 40],
            b"[]".to_vec(),
            second.into_bytes(),
            version.into_bytes(),
        ] {
            assert_ne!(bad, good);
            fs::write(path.join(REACHED), &bad).unwrap();
            let mut s = Store::open(path.clone()).unwrap();
            assert!(s.reached_unread());
            assert_eq!(s.kept("a"), 1, "its words are kept");
            assert_eq!(s.resume("a", &world, now), None);
            s.heard("a", now + 1).unwrap();
            let f = s.frame("a", now + 1).unwrap();
            let c = f.get("inbox").unwrap().get("coverage").unwrap();
            assert_eq!(c.get("complete"), Some(&Json::Bool(false)));
        }
        // A folder in its place is not read either, and stops nothing.
        fs::remove_file(path.join(REACHED)).unwrap();
        fs::create_dir(path.join(REACHED)).unwrap();
        assert!(Store::open(path).unwrap().reached_unread());
    }
    /// The words an inbox holds, by id, and whether it says that it has them all.
    fn holds(s: &mut Store, grant: &str, now: i64) -> (Vec<String>, bool) {
        let f = s.frame(grant, now).unwrap();
        let f = f.get("inbox").unwrap();
        let items = f.get("items").unwrap().arr().unwrap().iter();
        let whole = f.get("coverage").unwrap().get("complete") == Some(&Json::Bool(true));
        (
            items.map(|i| text(i, "id").unwrap().into()).collect(),
            whole,
        )
    }
    /// #9923: one Soul's file that cannot be taken stops nothing: it is set aside and named once, the other Souls have
    /// their words, and that Soul's inbox says for as long as a word is kept that some may be missing. Once the file can
    /// be read, a start brings its words back, beside those kept since, and none twice.
    #[test]
    fn i9923_one_file_that_cannot_be_read_is_set_aside_and_stops_nothing() {
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let mode = |file: &std::path::Path, mode| {
            fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
        };
        let ids = |ids: &[&str]| ids.iter().map(|i| (*i).to_owned()).collect::<Vec<_>>();
        let another = |of: &[u8], from: &str, to: &str| {
            let was = String::from_utf8(of.to_vec()).unwrap();
            assert!(was.contains(from));
            was.replace(from, to).into_bytes()
        };
        type Harm<'a> = &'a dyn Fn(&[u8]) -> Vec<u8>;
        let harms: [(&str, Harm); 7] = [
            ("cut", &|w| w[..w.len() / 2].to_vec()),
            ("empty", &|_| Vec::new()),
            ("no text", &|_| vec![0xff; 40]),
            ("too long", &|w| {
                let space = vec![b' '; usize::try_from(FILE_BYTES).unwrap()];
                [w.to_vec(), space].concat()
            }),
            ("newer", &|w| another(w, "\"version\":1", "\"version\":2")),
            ("another's", &|w| {
                another(w, "\"grant\":\"b\"", "\"grant\":\"d\"")
            }),
            ("closed", &|w| w.to_vec()),
        ];
        for (harm, harmed) in harms {
            let path = burst_dir(&format!("unread-{}", harm.replace(' ', "-")));
            let mut s = Store::open(path.clone()).unwrap();
            for (n, grant) in (1..).zip(["a", "b", "c"]) {
                s.register(grant, [1; 32], now).unwrap();
                s.put(grant, item(n, now), now).unwrap();
            }
            let file = s.file("b");
            drop(s);
            let good = fs::read(&file).unwrap();
            let bad = harmed(&good);
            fs::write(&file, &bad).unwrap();
            if harm == "closed" {
                mode(&file, 0);
                if File::open(&file).is_ok() {
                    println!("#9923 {harm}: not asked, this user reads every file");
                    continue;
                }
            }
            let aside = format!("{}.unread", file.file_name().unwrap().to_str().unwrap());
            let mut s = Store::open(path.clone())
                .unwrap_or_else(|e| panic!("{harm}: the store does not open: {e}"));
            assert_eq!(
                s.set_aside_now(),
                std::slice::from_ref(&aside),
                "{harm}: named"
            );
            assert_eq!(holds(&mut s, "a", now).0, ids(&["i_1"]), "{harm}");
            assert_eq!(holds(&mut s, "c", now).0, ids(&["i_3"]), "{harm}");
            assert!(!s.entries().contains_key("b"), "{harm}");
            assert!(!file.exists(), "{harm}");
            let kept = path.join(&aside);
            if harm != "closed" {
                assert_eq!(fs::read(&kept).unwrap(), bad, "{harm}: as it was");
            }
            // The Soul signs in again: everything is heard from here on, and yet a word may be missing.
            s.register("b", [1; 32], now).unwrap();
            s.heard("b", now).unwrap();
            assert_eq!(holds(&mut s, "b", now), (ids(&[]), false), "{harm}");
            s.heard("b", now + TTL).unwrap();
            assert!(holds(&mut s, "b", now + TTL).1, "{harm}: a day later");
            drop(s);

            // The next start names it no more. The Soul's inbox goes bad as well: neither is written over the other.
            let mut s = Store::open(path.clone()).unwrap();
            assert!(s.set_aside_now().is_empty(), "{harm}: named once");
            s.put("b", item(4, now + 1), now).unwrap();
            drop(s);
            let since = fs::read(&file).unwrap();
            fs::write(&file, b"{").unwrap();
            let s = Store::open(path.clone()).unwrap();
            assert_eq!(s.set_aside_now(), [format!("{aside}.2")], "{harm}");
            drop(s);
            assert_eq!(fs::read(path.join(format!("{aside}.2"))).unwrap(), b"{");

            // Both can be read again, as where a newer build is back or the owner is put right.
            mode(&kept, 0o600);
            fs::write(&kept, &good).unwrap();
            fs::write(path.join(format!("{aside}.2")), &since).unwrap();
            let mut s = Store::open(path.clone()).unwrap();
            assert_eq!(holds(&mut s, "b", now).0, ids(&["i_2", "i_4"]), "{harm}");
            assert_eq!(holds(&mut s, "a", now).0, ids(&["i_1"]), "{harm}");
            assert!(s.unread.is_empty(), "{harm}");
            drop(s);
            let left = fs::read_dir(&path).unwrap().map(|f| f.unwrap().file_name());
            let left: Vec<_> = left.map(|n| n.into_string().unwrap()).collect();
            assert!(!left.iter().any(|n| n.contains(UNREAD)), "{harm}: {left:?}");
            // Said again by the world, it is still one word.
            let mut s = Store::open(path).unwrap();
            s.put("b", item(2, now), now).unwrap();
            assert_eq!(holds(&mut s, "b", now).0, ids(&["i_2", "i_4"]), "{harm}");
        }
    }
    /// #9923: a file set aside is private and does not outlive the words in it: it goes a day after it was written, and at
    /// once with its Soul's inbox. A word read and let go since does not come back with it.
    #[test]
    fn i9923_a_file_set_aside_goes_with_its_words_and_with_its_soul() {
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let path = burst_dir("unread-goes");
        let begin = || {
            let mut s = Store::open(path.clone()).unwrap();
            s.register("b", [1; 32], now).unwrap();
            s.put("b", item(2, now), now).unwrap();
            let file = s.file("b");
            drop(s);
            let good = fs::read(&file).unwrap();
            fs::write(&file, &good[..good.len() / 2]).unwrap();
            let s = Store::open(path.clone()).unwrap();
            let aside = path.join(&s.set_aside_now()[0]);
            assert!(aside.exists());
            (s, aside, good)
        };
        let (mut s, aside, _) = begin();
        let goes = s.let_unread_go(now).expect("it is there");
        assert!((now + TTL - 1_000..=now + TTL + 60_000).contains(&goes));
        assert!(aside.exists());
        assert_eq!(s.let_unread_go(goes), None);
        assert!(!aside.exists(), "a day later");
        drop(s);
        let (mut s, aside, _) = begin();
        s.register("b", [1; 32], now).unwrap();
        s.remove("b").unwrap();
        assert!(!aside.exists(), "its Soul's inbox was removed");
        drop(s);
        // One written longer ago than a word is kept goes at the start that finds it.
        let (s, aside, good) = begin();
        drop(s);
        fs::write(&aside, &good).unwrap();
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_millis(crate::unix_ms())
            - std::time::Duration::from_millis(u64::try_from(TTL).unwrap());
        File::options()
            .write(true)
            .open(&aside)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let s = Store::open(path.clone()).unwrap();
        assert!(!aside.exists() && !s.entries().contains_key("b"));
        drop(s);
        // The word came again since, and was read and let go.
        let (mut s, aside, good) = begin();
        s.register("b", [1; 32], now).unwrap();
        s.put("b", item(2, now), now).unwrap();
        s.ack("b", &["i_2".into()], None).unwrap();
        drop(s);
        fs::write(&aside, &good).unwrap();
        let mut s = Store::open(path.clone()).unwrap();
        assert!(!aside.exists());
        assert_eq!(holds(&mut s, "b", now).0, Vec::<String>::new());
    }
    /// #9923: a good file there is no room for is set aside too, and comes back whole at the first start with room for it.
    #[test]
    fn i9923_an_inbox_there_is_no_room_for_comes_back_at_the_first_start_with_room() {
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let path = burst_dir("unread-no-room");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("0", [1; 32], now).unwrap();
        s.put("0", item(1, now), now).unwrap();
        let e = s.entries()["0"].clone();
        for n in 1..=REGISTRATIONS {
            let grant = n.to_string();
            fs::write(s.file(&grant), e.json(&grant).to_json()).unwrap();
        }
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        assert_eq!(s.entries().len(), REGISTRATIONS);
        let [aside] = s.set_aside_now() else {
            panic!("one too many: {:?}", s.set_aside_now())
        };
        let aside = path.join(aside);
        let out = (0..=REGISTRATIONS).map(|n| n.to_string());
        let out: Vec<_> = out.filter(|g| !s.entries().contains_key(g)).collect();
        let [out] = &out[..] else {
            panic!("one is out: {out:?}")
        };
        drop(s);
        // Still no room: it stays, and is named no more.
        let mut s = Store::open(path.clone()).unwrap();
        assert!(s.set_aside_now().is_empty() && aside.exists());
        assert!(!s.entries().contains_key(out));
        let one = s.entries().keys().next().unwrap().clone();
        s.remove(&one).unwrap();
        drop(s);
        let mut s = Store::open(path).unwrap();
        assert!(!aside.exists());
        assert_eq!(s.entries().len(), REGISTRATIONS);
        assert_eq!(holds(&mut s, out, now).0, ["i_1"], "its word is back");
    }
    /// #9923: the gateway's own opening goes on past such a file and says once which it is: no Soul's name, no word.
    #[tokio::test]
    async fn i9923_the_gateway_opens_past_the_file_and_says_which_it_is() {
        let now = i64::try_from(crate::unix_ms()).unwrap();
        let path = burst_dir("unread-said");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("soul-b", [1; 32], now).unwrap();
        let file = s.file("soul-b");
        drop(s);
        fs::write(&file, b"{").unwrap();
        for times in [1, 0] {
            let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let to = said.clone();
            let log = move |line: &str| to.lock().unwrap().push(line.to_owned());
            let profiles = path.with_extension("souls");
            let opened = crate::inbox::Runtime::open_when_free(path.clone(), profiles, &log).await;
            drop(opened.unwrap_or_else(|e| panic!("it does not open: {e}")));
            let said = said.lock().unwrap();
            println!("#9923 {said:?}");
            let name = file.file_name().unwrap().to_str().unwrap();
            let its = said.iter().filter(|line| line.contains(name));
            assert_eq!(its.count(), times);
            assert!(!said.iter().any(|line| line.contains("soul-b")));
        }
    }
    /// #7045: a burst is kept in memory under the store's lock, then written with one file for each recipient; the
    /// store opened again from its folder holds every word.
    #[test]
    fn a_burst_is_written_once_for_each_recipient_and_survives_reopening() {
        let path = burst_dir("burst");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        s.register("b", [2; 32], 1000).unwrap();
        let (kept, flush) = s.put_burst(burst(&[("a", 1), ("b", 2), ("a", 3)]), 1000);
        assert!(kept.iter().all(|(_, ok)| *ok));
        assert_eq!(
            flush.files.len(),
            2,
            "one file for each recipient, not one a word"
        );
        assert!(flush.write().is_empty());
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        assert_eq!((s.items("a"), s.items("b")), (2, 1));
        fs::remove_dir_all(path).unwrap();
    }
    /// #7045: a commit that lands between a burst and its flush is newer; the flush never writes the older state over
    /// it.
    #[test]
    fn a_commit_between_a_burst_and_its_flush_is_not_overwritten() {
        let path = burst_dir("commit-between");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        let (_, flush) = s.put_burst(burst(&[("a", 1), ("a", 2)]), 1000);
        s.ack("a", &["i_1".into()], None).unwrap();
        assert!(flush.write().is_empty());
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        assert_eq!(s.items("a"), 1, "the acknowledged word stays acknowledged");
        fs::remove_dir_all(path).unwrap();
    }
    /// #7045: a recipient removed between a burst and its flush is not brought back by the flush.
    #[test]
    fn a_remove_between_a_burst_and_its_flush_is_not_undone() {
        let path = burst_dir("remove-between");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        let (_, flush) = s.put_burst(burst(&[("a", 1)]), 1000);
        s.remove("a").unwrap();
        assert!(flush.write().is_empty());
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        assert!(
            !s.entries().contains_key("a"),
            "the removed recipient stays removed"
        );
        fs::remove_dir_all(path).unwrap();
    }
    /// #7045: a file the flush cannot write is reported for its recipient alone, and written with the next burst.
    #[test]
    fn a_failed_write_is_reported_and_written_with_the_next_burst() {
        let path = burst_dir("failed-write");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        s.register("b", [2; 32], 1000).unwrap();
        // A folder where a's file is first written makes that write fail.
        let blocked = s.file("a").with_extension("pending");
        fs::create_dir(&blocked).unwrap();
        let (_, flush) = s.put_burst(burst(&[("a", 1), ("b", 2)]), 1000);
        let failed = flush.write();
        assert_eq!(failed, BTreeSet::from(["a".to_string()]));
        s.unwritten(failed);
        fs::remove_dir(&blocked).unwrap();
        let (_, flush) = s.put_burst(Vec::new(), 1000);
        assert!(flush.write().is_empty());
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        assert_eq!((s.items("a"), s.items("b")), (1, 1));
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn retained_items_survive_restart_and_ack_is_recipient_bound() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-5751/store-restart");
        let _ = std::fs::remove_dir_all(&path);
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        s.register("b", [2; 32], 1000).unwrap();
        s.put("a", item(1, 1000), 1000).unwrap();
        let f = s.frame("a", 2000).unwrap();
        assert_eq!(
            f.get("inbox")
                .unwrap()
                .get("items")
                .unwrap()
                .arr()
                .unwrap()
                .len(),
            1
        );
        drop(s);
        let mut s = Store::open(path.clone()).unwrap();
        s.ack("b", &["i_1".into()], None).unwrap();
        assert_eq!(s.items("a"), 1);
        s.put("a", item(1, 1000), 2000).unwrap();
        assert_eq!(s.items("a"), 1);
        s.ack("a", &["i_1".into()], None).unwrap();
        drop(s);
        assert_eq!(Store::open(path.clone()).unwrap().items("a"), 0);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn count_expiry_and_loss_snapshot_ack_do_not_erase_later_losses() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-5751/store-loss");
        let _ = std::fs::remove_dir_all(&path);
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        for n in 0..65 {
            s.put("a", item(n, 1000), 1000).unwrap();
        }
        assert_eq!(s.items("a"), 64);
        let f = s.frame("a", 1000).unwrap();
        let inbox = f.get("inbox").unwrap();
        let loss = inbox.get("lossId").unwrap().str().unwrap().to_owned();
        assert_eq!(
            inbox.get("losses").unwrap().get("overflow"),
            Some(&Json::Int(1))
        );
        s.put("a", item(66, 1000), 1000).unwrap();
        s.ack("a", &[], Some(&loss)).unwrap();
        let f = s.frame("a", 1000 + TTL).unwrap();
        let inbox = f.get("inbox").unwrap();
        assert_eq!(
            inbox.get("losses").unwrap().get("overflow"),
            Some(&Json::Int(1))
        );
        assert_eq!(
            inbox.get("losses").unwrap().get("expired"),
            Some(&Json::Int(64))
        );
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn byte_limit_future_expiry_and_failed_ack_are_explicit() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-5751/store-bytes");
        let _ = std::fs::remove_dir_all(&path);
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        for n in 0..20 {
            let mut i = item(n, 1000);
            i.words = Some("x".repeat(4096));
            s.put("a", i, 1000).unwrap();
        }
        assert!(bytes(&s.entries["a"]) <= BYTES);
        assert!(s.items("a") < 20);
        let before = s.entries["a"].overflow;
        let mut large = item(30, 1000);
        large.words = Some("x".repeat(4097));
        s.put("a", large, 1000).unwrap();
        assert_eq!(s.entries["a"].overflow, before + 1);
        let mut future = item(31, 1000 + TTL * 100);
        future.words = Some("future time is untrusted".into());
        s.put("a", future, 1000).unwrap();
        let original = s.path.clone();
        s.path = s.path.join("missing");
        assert!(s.ack("a", &["i_31".into()], None).is_err());
        assert!(
            s.entries["a"]
                .items
                .iter()
                .any(|i| text(i, "id") == Some("i_31")),
            "failed persistence cannot delete memory either"
        );
        s.path = original;
        let f = s.frame("a", 1000 + TTL).unwrap();
        assert!(
            f.get("inbox")
                .unwrap()
                .get("items")
                .unwrap()
                .arr()
                .unwrap()
                .is_empty(),
            "future saidAt cannot bypass retention"
        );
        assert_eq!(
            std::fs::metadata(s.file("a")).unwrap().permissions().mode() & 0o777,
            0o600
        );
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn old_registration_loss_ack_cannot_erase_a_new_registration_loss() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-5751/store-generation");
        let _ = std::fs::remove_dir_all(&path);
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        let mut large = item(1, 1000);
        large.words = Some("x".repeat(4097));
        s.put("a", large.clone(), 1000).unwrap();
        let f = s.frame("a", 1000).unwrap();
        let old = f
            .get("inbox")
            .unwrap()
            .get("lossId")
            .unwrap()
            .str()
            .unwrap();
        s.remove("a").unwrap(); // An explicit revocation starts a new retention generation.
        s.register("a", [2; 32], 1000).unwrap();
        s.put("a", large, 1000).unwrap();
        s.ack("a", &[], Some(old)).unwrap();
        let f = s.frame("a", 1000).unwrap();
        assert_eq!(
            f.get("inbox")
                .unwrap()
                .get("losses")
                .unwrap()
                .get("overflow"),
            Some(&Json::Int(1))
        );
        assert_ne!(
            f.get("inbox").unwrap().get("lossId").unwrap().str(),
            Some(old)
        );
        std::fs::remove_dir_all(path).unwrap();
    }

    fn scratch(label: &str) -> PathBuf {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-5751")
            .join(label);
        let _ = std::fs::remove_dir_all(&path);
        path
    }
    fn overflow(f: &Json) -> Option<&Json> {
        f.get("inbox")?.get("losses")?.get("overflow")
    }

    #[test]
    fn c2_registry_bound_refuses_new_recipients_explicitly_and_survives_restart() {
        let path = scratch("store-registry");
        let mut s = Store::open(path.clone()).unwrap();
        for n in 0..REGISTRATIONS {
            s.register(&format!("r{n}"), [1; 32], 1000).unwrap();
        }
        let refused = s.register("late", [1; 32], 1000).unwrap_err();
        assert_eq!(refused.to_string(), "inbox-registration-full");
        // Words for a refused recipient are never kept anywhere.
        s.put("late", item(1, 1000), 1000).unwrap();
        assert!(!s.entries.contains_key("late"));
        assert_eq!(fs::read_dir(&path).unwrap().count(), REGISTRATIONS);
        // A registered recipient still renews in place while the registry is full.
        s.register("r0", [2; 32], 2000).unwrap();
        s.put("r0", item(2, 2000), 2000).unwrap();
        drop(s);
        let mut s = Store::open(path.clone()).unwrap();
        assert_eq!(s.entries.len(), REGISTRATIONS);
        assert_eq!(s.items("r0"), 1);
        assert!(
            s.register("late", [1; 32], 2000).is_err(),
            "a restart cannot widen the registry"
        );
        s.remove("r1").unwrap();
        s.register("late", [1; 32], 2000).unwrap();
        assert_eq!(s.entries.len(), REGISTRATIONS);
        assert_eq!(fs::read_dir(&path).unwrap().count(), REGISTRATIONS);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn c2_global_bound_evicts_the_oldest_word_and_charges_its_own_recipient() {
        let path = scratch("store-global");
        let mut s = Store::open(path.clone()).unwrap();
        let words = |n: u64, at: i64| Item {
            words: Some("w".repeat(4000)),
            ..item(1_000_000 + n, at)
        };
        let size = |i: &Item, now: i64| {
            let mut j = item_json(i);
            if let Json::Obj(v) = &mut j {
                v.push(("retainedAt".into(), Json::Int(now.into())));
            }
            j.to_json().len()
        };
        // The oldest retained words in the gateway belong to "a".
        s.register("a", [1; 32], 1000).unwrap();
        for n in 0..COUNT as u64 {
            s.put("a", words(n, 1000), 1000).unwrap();
        }
        // Later full inboxes for other recipients, up to just under the global bound.
        s.register("b0", [1; 32], 2000).unwrap();
        for n in 0..COUNT as u64 {
            s.put("b0", words(n, 2000), 2000).unwrap();
        }
        let full = s.entries["b0"].clone();
        let per = bytes(&full);
        let mut total = bytes(&s.entries["a"]) + per;
        let mut n = 1;
        while total + per <= GLOBAL_BYTES {
            s.commit(&format!("b{n}"), full.clone()).unwrap();
            total += per;
            n += 1;
        }
        s.register("pad", [1; 32], 2500).unwrap();
        let mut k = 0;
        while total + size(&words(k, 2500), 2500) <= GLOBAL_BYTES {
            s.put("pad", words(k, 2500), 2500).unwrap();
            total += size(&words(k, 2500), 2500);
            k += 1;
        }
        assert_eq!(s.entries.values().map(bytes).sum::<usize>(), total);
        s.register("new", [1; 32], 3000).unwrap();
        let before: BTreeMap<String, u64> = s
            .entries
            .iter()
            .map(|(g, e)| (g.clone(), e.overflow))
            .collect();
        let (kept, fresh) = (s.items("a"), words(9, 3000));
        assert!(total + size(&fresh, 3000) > GLOBAL_BYTES);
        s.put("new", fresh, 3000).unwrap();
        assert_eq!(
            (s.items("new"), s.entries["new"].overflow),
            (1, 0),
            "the global bound keeps the newest words"
        );
        let charged = s.entries["a"].overflow - before["a"];
        assert!(charged >= 1, "the oldest retained word is the one removed");
        assert_eq!(s.items("a") as u64, kept as u64 - charged);
        for (g, e) in &s.entries {
            if g != "a" {
                assert_eq!(
                    e.overflow, before[g],
                    "only the oldest word's recipient is charged"
                );
            }
        }
        assert!(s.entries.values().map(bytes).sum::<usize>() <= GLOBAL_BYTES);
        drop(s);
        let mut s = Store::open(path.clone()).unwrap();
        assert!(s.entries.values().map(bytes).sum::<usize>() <= GLOBAL_BYTES);
        assert_eq!(s.items("new"), 1);
        assert_eq!(
            overflow(&s.frame("a", 3000).unwrap()),
            Some(&Json::Int((before["a"] + charged).into())),
            "the eviction is reported to its own recipient after a restart"
        );
        assert_eq!(
            overflow(&s.frame("new", 3000).unwrap()),
            Some(&Json::Int(0))
        );
        fs::remove_dir_all(path).unwrap();
    }

    fn big(n: u64, at: i64) -> Item {
        Item {
            words: Some("w".repeat(4000)),
            ..item(1_000_000 + n, at)
        }
    }
    fn size(i: &Item, now: i64) -> usize {
        let mut j = item_json(i);
        if let Json::Obj(v) = &mut j {
            v.push(("retainedAt".into(), Json::Int(now.into())));
        }
        j.to_json().len()
    }
    /// Later recipients' words, retained at `at`, to within one short word of the global bound.
    fn fill(s: &mut Store, at: i64) {
        s.register("b0", [1; 32], at).unwrap();
        for n in 0..COUNT as u64 {
            s.put("b0", big(n, at), at).unwrap();
        }
        let full = s.entries["b0"].clone();
        let per = bytes(&full);
        let mut n = 1;
        while s.total + per <= GLOBAL_BYTES {
            s.commit(&format!("b{n}"), full.clone()).unwrap();
            n += 1;
        }
        s.register("pad", [1; 32], at).unwrap();
        let mut k = 0;
        while k < COUNT as u64 && s.total + size(&big(k, at), at) <= GLOBAL_BYTES {
            s.put("pad", big(k, at), at).unwrap();
            k += 1;
        }
        s.register("pad2", [1; 32], at).unwrap();
        let mut k = 0;
        while k < COUNT as u64 && s.total + size(&item(2_000_000 + k, at), at) <= GLOBAL_BYTES {
            s.put("pad2", item(2_000_000 + k, at), at).unwrap();
            k += 1;
        }
        assert_eq!(s.total, s.entries.values().map(bytes).sum::<usize>());
    }
    fn losses(s: &Store) -> BTreeMap<String, (u64, u64)> {
        s.entries
            .iter()
            .map(|(g, e)| (g.clone(), (e.overflow, e.expired)))
            .collect()
    }
    /// Every recipient except those named keeps its losses.
    fn others_unchanged(s: &Store, before: &BTreeMap<String, (u64, u64)>, named: &[&str]) {
        for (g, e) in &s.entries {
            if !named.contains(&g.as_str()) {
                assert_eq!((e.overflow, e.expired), before[g], "{g} was charged");
            }
        }
        assert_eq!(s.total, s.entries.values().map(bytes).sum::<usize>());
        assert!(s.total <= GLOBAL_BYTES);
        let fresh: BTreeMap<String, i64> = s
            .entries
            .iter()
            .map(|(g, e)| (g.clone(), stale_at(e)))
            .collect();
        assert_eq!(
            s.stale_at, fresh,
            "the stale times are kept with every change"
        );
    }

    #[test]
    fn c2_a_word_past_its_lifetime_is_expired_not_overflow_when_the_global_bound_is_reached() {
        let path = scratch("store-global-expired");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("a", [1; 32], 1000).unwrap();
        for n in 0..COUNT as u64 {
            s.put("a", big(n, 1000), 1000).unwrap();
        }
        let now = 1000 + TTL;
        fill(&mut s, now - 500);
        s.register("new", [1; 32], now).unwrap();
        let (before, kept) = (losses(&s), s.items("a") as u64);
        assert!(kept > 0);
        assert!(s.total + size(&big(9, now), now) > GLOBAL_BYTES);
        s.put("new", big(9, now), now).unwrap();
        assert_eq!((s.items("new"), s.entries["new"].overflow), (1, 0));
        assert_eq!(
            (s.entries["a"].overflow, s.entries["a"].expired),
            (before["a"].0, before["a"].1 + kept),
            "words already past 24 h are counted as expired, never as overflow"
        );
        assert_eq!(s.items("a"), 0);
        others_unchanged(&s, &before, &["a", "new"]);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn c2_expiry_frees_part_of_the_room_and_the_oldest_live_word_makes_the_rest() {
        let path = scratch("store-global-partial");
        let mut s = Store::open(path.clone()).unwrap();
        let now = 1000 + TTL;
        // "l" keeps live words retained at 1200: older in the gateway than the stale word below.
        s.register("l", [1; 32], 1200).unwrap();
        for n in 0..2 {
            s.put("l", big(n, 1200), 1200).unwrap();
        }
        // "s" keeps one short word said at 1000 and retained at 1500: past its lifetime at `now`.
        s.register("s", [1; 32], 1500).unwrap();
        s.put("s", item(1, 1000), 1500).unwrap();
        fill(&mut s, now - 500);
        s.register("new", [1; 32], now).unwrap();
        let before = losses(&s);
        // Expiring the short word alone cannot make room for a full-size word.
        let need = s.total + size(&big(9, now), now) - GLOBAL_BYTES;
        assert!(need > size(&item(1, 1000), 1500));
        s.put("new", big(9, now), now).unwrap();
        assert_eq!((s.items("new"), s.entries["new"].overflow), (1, 0));
        assert_eq!(
            (
                s.items("s"),
                s.entries["s"].overflow,
                s.entries["s"].expired
            ),
            (0, before["s"].0, before["s"].1 + 1),
            "the stale word is expired, not counted as overflow"
        );
        assert_eq!(
            (
                s.items("l"),
                s.entries["l"].overflow,
                s.entries["l"].expired
            ),
            (1, before["l"].0 + 1, before["l"].1),
            "the oldest live word makes the rest of the room"
        );
        others_unchanged(&s, &before, &["l", "s", "new"]);
        drop(s);
        let s = Store::open(path.clone()).unwrap();
        others_unchanged(&s, &before, &["l", "s", "new"]);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn c2_the_global_bound_can_evict_the_newcomers_own_oldest_word() {
        let path = scratch("store-global-own");
        let mut s = Store::open(path.clone()).unwrap();
        s.register("new", [1; 32], 1000).unwrap();
        for n in 0..4 {
            s.put("new", big(n, 1000), 1000).unwrap();
        }
        fill(&mut s, 2000);
        let before = losses(&s);
        assert!(s.total + size(&big(9, 3000), 3000) > GLOBAL_BYTES);
        s.put("new", big(9, 3000), 3000).unwrap();
        let e = &s.entries["new"];
        assert_eq!((e.items.len(), e.overflow), (4, before["new"].0 + 1));
        assert_eq!(text(&e.items[0], "id"), Some("i_1000001"), "oldest went");
        assert_eq!(text(&e.items[3], "id"), Some("i_1000009"), "newest stays");
        others_unchanged(&s, &before, &["new"]);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn c2_the_global_bound_evicts_oldest_first_across_several_recipients() {
        let path = scratch("store-global-several");
        let mut s = Store::open(path.clone()).unwrap();
        // Two short words, then full-size words, all older than the rest of the gateway.
        s.register("a1", [1; 32], 1000).unwrap();
        s.put("a1", item(1, 1000), 1000).unwrap();
        s.register("a2", [1; 32], 1100).unwrap();
        s.put("a2", item(2, 1100), 1100).unwrap();
        s.register("a3", [1; 32], 1200).unwrap();
        for n in 0..4 {
            s.put("a3", big(n, 1200), 1200).unwrap();
        }
        fill(&mut s, 2000);
        s.register("new", [1; 32], 3000).unwrap();
        let before = losses(&s);
        // Less than one short word is free, so the two short words cannot make room alone.
        let need = s.total + size(&big(9, 3000), 3000) - GLOBAL_BYTES;
        let short = size(&item(1, 1000), 1000) + size(&item(2, 1100), 1100);
        assert!(need > short);
        s.put("new", big(9, 3000), 3000).unwrap();
        assert_eq!((s.items("new"), s.entries["new"].overflow), (1, 0));
        for (g, left) in [("a1", 0), ("a2", 0), ("a3", 3)] {
            assert_eq!(s.items(g), left, "{g}");
            assert_eq!(s.entries[g].overflow, before[g].0 + 1, "{g}");
        }
        others_unchanged(&s, &before, &["a1", "a2", "a3", "new"]);
        drop(s);
        let mut s = Store::open(path.clone()).unwrap();
        for g in ["a1", "a2", "a3"] {
            assert_eq!(
                overflow(&s.frame(g, 3000).unwrap()),
                Some(&Json::Int((before[g].0 + 1).into())),
                "{g} after a restart"
            );
        }
        fs::remove_dir_all(path).unwrap();
    }
}
