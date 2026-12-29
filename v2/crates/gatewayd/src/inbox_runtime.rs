//! Authenticated capture has no hub session, presence update, intent, or wake request.
use super::{
    Recipient, array,
    bell::{self, Bells},
    map,
    store::Store,
};
use crate::{Gateway, token::Grant};
use replica::effects::Actor;
use replica::encode::{Value, decode, encode, from_hex};
use replica::ids::{Hash, Purpose, sha256};
use replica::rules::json::{self, Value as Json};
use replica::sync::wire;
use replica::views::SAMPLE_US;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Semaphore, watch};

enum Profile {
    Available(String),
    Retired,
    Unavailable,
}

/// What a proof that this Soul owns its body found (#7104). `Unanswered`: the world did not answer in time (its link
/// down, an ask past its 3 s, the proof past its 5 s). That is not a "no": the capture keeps listening, and words said
/// meanwhile wait for the next proof. `Refused`: the world answered, and its records do not prove the body. `Bodiless`: it
/// answered that this Soul has none (#10063).
enum Owner {
    /// The recipient, the stream it was proven on, and the sequence the world had sealed when it was.
    Proven(Recipient, Hash, u64),
    Refused,
    Bodiless,
    Unanswered,
}
/// What a proof that found no recipient met: an ask the world did not answer, or its word that the Soul has no body.
#[derive(Default)]
struct Met {
    unanswered: AtomicBool,
    bodiless: AtomicBool,
}

/// How many times in turn a capture that gets no further asks for the same words again (#9515). A try that brings a
/// word not had before starts the count anew.
const TRIES: u32 = 5;
/// A capture's tries to have what it missed (#9515).
#[derive(Default)]
struct Tries {
    /// The second it last asked from.
    asked: Option<u64>,
    /// The newest word it had, by its sequence, and whether it had one since it last asked: that is getting further,
    /// though a whole burst is said in one second.
    newest: Option<u64>,
    brought: bool,
    /// How many times in turn it was let go and had got no further.
    stuck: u32,
}
impl Tries {
    fn ask(&mut self, from: Option<u64>) {
        (self.asked, self.brought) = (from, false);
    }
    fn word(&mut self, sequence: u64) {
        self.brought |= self.newest < Some(sequence);
        self.newest = self.newest.max(Some(sequence));
    }
    /// Another body, another world, or a world back from an older state: its sequences are not those had.
    fn anew(&mut self) {
        self.newest = None;
    }
    /// The capture was let go while words were `owed` to it, having heard to `heard_to`. Whether it gives them up.
    fn let_go(&mut self, owed: bool, heard_to: Option<u64>) -> bool {
        let further = self.brought || heard_to != self.asked;
        self.stuck = if owed && !further { self.stuck + 1 } else { 0 };
        let up = self.stuck == TRIES;
        if up {
            self.stuck = 0;
        }
        up
    }
}
/// #9515: how often, ms, it is written how far each Soul's words were heard. A gateway that ends leaves that much more
/// to be asked again; what comes twice is told by its id and kept once.
const REACHED_EVERY: i64 = 5_000;
/// #9515: whom a capture hears for, and where: the world, the body, and the name it is called by. What was heard for one
/// is not asked from for another.
fn heard_for(world: &Hash, r: &Recipient) -> [u8; 32] {
    let of = Value::Array(vec![
        Value::Bytes(world.to_bytes()),
        r.body.to_value(),
        Value::Bytes(r.name.as_bytes().to_vec()),
    ]);
    sha256(&encode(&of).unwrap_or_default())
}
/// #10063: how long after its last client a Soul counts as gone, ms. A body is made only by an intent of the Soul's own,
/// which waits at most 10 s for the world ([`crate::world_link::DEADLINE`]): past this no other body is made for it.
pub(super) const GONE_AFTER: i64 = 30_000;
/// #10063: how long the world's answer for a gone Soul stands, µs ([`Runtime::rests`]). Nothing is known that changes it
/// and is not told in another way; it is asked now and then all the same.
pub(super) const RESTS_FOR: u64 = 60_000_000;
/// #7104: a guard on memory, not a plan: addressed words held while their proof goes unanswered, as many as one Soul
/// keeps. Past it the oldest are let go, counted as overflow for that Soul (the loss its client reads) and in the
/// gateway's gauge ([`Runtime::let_go`]).
const WAITING: usize = 64;

/// #7147: the name a second opener of a kept-inbox folder is refused with while another runtime holds it. Two
/// runtimes on one folder each had a writer of their own and shared one `.pending` copy, and corrupted each other's
/// files; a runtime holds the folder for its whole life and never shares it.
pub const HELD: &str = "inbox-folder-held";

/// #7147: how often an opener refused with [`HELD`] tries again, and after how many tries (30 s) it says again that
/// it still waits.
const RETRY: Duration = Duration::from_millis(100);
const SAY_AGAIN: u64 = 300;

/// #7147: takes the folder's lock, an OS file lock on its `held` file (`flock`, let go by the kernel when the file is
/// closed or its process ends however it ends, and not handed to a child process: std opens files close-on-exec).
/// Refused with [`HELD`] while another runtime holds it.
fn hold(path: &Path) -> io::Result<File> {
    std::fs::create_dir_all(path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path.join("held"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => {
            Err(io::Error::new(io::ErrorKind::WouldBlock, HELD))
        }
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// #7147: whether an open was refused because another runtime holds the folder.
pub fn held(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::WouldBlock && e.to_string() == HELD
}

/// What the kept-words writer is handed: a proven word (who it is for, and the runtime its bell rings on), a
/// reminder that an entry changed in memory waits to be written, or how far each Soul's words were heard
/// ([`Store::reached_now`]), to be written once the words handed before it are.
enum Job {
    Word(Arc<Gateway>, Grant, super::Item, tokio::runtime::Handle),
    Flush,
    Reached(Arc<Gateway>, super::store::Reached),
}

/// #7045: the kept-words writer's gauge: words handed to it and not yet taken, the largest burst and the slowest flush
/// (µs) since the gateway started, and whether it has stopped.
#[derive(Default)]
struct Writing {
    waiting: AtomicU64,
    largest: AtomicU64,
    slowest_us: AtomicU64,
    stopped: AtomicBool,
    /// #7104: addressed words let go past [`WAITING`] while their proofs went unanswered.
    unproven: AtomicU64,
}

/// Tests: the capture's beats, given one by one by the test and not by the clock, so that what is asked in a beat is
/// counted in beats, however busy the machine is.
#[cfg(test)]
pub(super) struct Beats {
    given: Semaphore,
    taken: AtomicU64,
    /// How many of them the capture is done with.
    done: watch::Sender<u64>,
}
#[cfg(test)]
impl Beats {
    pub(super) fn new() -> Self {
        Self {
            given: Semaphore::new(0),
            taken: AtomicU64::new(0),
            done: watch::channel(0).0,
        }
    }
    /// The capture waits for its next one: it is done with those before.
    async fn next(&self) {
        self.done.send_replace(self.taken.load(Ordering::SeqCst));
        self.given.acquire().await.unwrap().forget();
        self.taken.fetch_add(1, Ordering::SeqCst);
    }
    /// Gives one, and waits until the capture is done with it.
    pub(super) async fn give(&self) {
        let nth = self.taken.load(Ordering::SeqCst) + 1;
        self.given.add_permits(1);
        let mut done = self.done.subscribe();
        done.wait_for(|n| *n >= nth).await.unwrap();
    }
}

pub struct Runtime {
    store: Mutex<Store>,
    /// #7045: the kept words' writer, a thread of its own. The store syncs each file it writes to disk; a capture that
    /// wrote on the gateway's own threads held every socket's answers on a busy disk, and its queue filled. The writer
    /// keeps every word waiting at once, writes each changed file once after the store's lock is let go
    /// ([`Store::put_burst`]), then rings and notifies.
    writer: std::sync::mpsc::Sender<Job>,
    writing: Arc<Writing>,
    profiles: PathBuf,
    running: Mutex<BTreeSet<String>>,
    reads: Semaphore,
    changed: watch::Sender<u64>,
    bells: Mutex<Bells>,
    ringing: Mutex<BTreeSet<String>>,
    loopback: AtomicBool,
    grace_ms: AtomicU64,
    /// #9515: when it was last handed over to be written how far each Soul's words were heard, Unix ms.
    reached_at: AtomicI64,
    #[cfg(test)]
    pub(super) beats: std::sync::OnceLock<Beats>,
    /// #7147: the folder's lock, held for this runtime's life. The writer holds the runtime through each burst it
    /// writes, so the lock is let go only after the last file this runtime writes is on disk.
    _held: File,
}
impl Runtime {
    /// Opens the kept-inbox folder, or is refused with [`HELD`] while another runtime holds it: never shared.
    pub fn open(path: PathBuf, profiles: PathBuf) -> io::Result<Arc<Self>> {
        let held = hold(&path)?;
        let bells = Mutex::new(Bells::open(path.join("bells"))?);
        let store = Mutex::new(Store::open(path)?);
        let (writer, jobs) = std::sync::mpsc::channel();
        let writing = Arc::new(Writing::default());
        let runtime = Arc::new(Self {
            bells,
            store,
            writer,
            writing: writing.clone(),
            profiles,
            running: Mutex::new(BTreeSet::new()),
            reads: Semaphore::new(4),
            changed: watch::channel(0).0,
            ringing: Mutex::new(BTreeSet::new()),
            loopback: AtomicBool::new(false),
            grace_ms: AtomicU64::new(30_000),
            reached_at: AtomicI64::new(0),
            #[cfg(test)]
            beats: std::sync::OnceLock::new(),
            _held: held,
        });
        let weak = Arc::downgrade(&runtime);
        std::thread::Builder::new()
            .name("kept-words".into())
            .spawn(move || {
                // Marks the writer stopped however it ends, a panic included: the gauge says so and a stopping
                // gateway does not wait for words nobody will write.
                struct Stopped(Arc<Writing>);
                impl Drop for Stopped {
                    fn drop(&mut self) {
                        self.0.stopped.store(true, Ordering::SeqCst);
                    }
                }
                let stopped = Stopped(writing);
                write_kept(weak, jobs, &stopped.0);
            })?;
        Ok(runtime)
    }
    /// #7147: opens the folder once the runtime that holds it has gone: an overlapping restart's new gateway waits
    /// for the old one to write its last words and end, and discards none. Each refusal is [`HELD`], said in `log`
    /// when it starts and every 30 s while it lasts; any other failure ends the wait.
    pub async fn open_when_free(
        path: PathBuf,
        profiles: PathBuf,
        log: &(dyn Fn(&str) + Send + Sync),
    ) -> io::Result<Arc<Self>> {
        let mut refused: u64 = 0;
        loop {
            match Self::open(path.clone(), profiles.clone()) {
                Err(e) if held(&e) => {
                    if refused.is_multiple_of(SAY_AGAIN) {
                        log(&format!(
                            "{HELD}: another gateway holds the kept inbox; waiting for it to end"
                        ));
                    }
                    refused += 1;
                    tokio::time::sleep(RETRY).await;
                }
                Err(e) => return Err(e),
                Ok(runtime) => {
                    if refused > 0 {
                        log("kept inbox: the other gateway has ended; taken");
                    }
                    for name in runtime.store().set_aside_now() {
                        log(&format!(
                            "kept inbox: one Soul's file cannot be taken and is set aside as {name}: its inbox says that words may be missing"
                        ));
                    }
                    if runtime.store().reached_unread() {
                        log(
                            "kept inbox: how far words were heard cannot be read, and counts as no record: words said while no gateway ran may be missing",
                        );
                    }
                    return Ok(runtime);
                }
            }
        }
    }
    /// #7045: the kept-words writer's gauge, for the hub's line.
    pub fn gauge(&self) -> String {
        let w = &self.writing;
        format!(
            "kept words: {} writes waiting for the writer, largest burst {}, slowest flush {} ms, {} let go unproven{}",
            w.waiting.load(Ordering::SeqCst),
            w.largest.load(Ordering::SeqCst),
            w.slowest_us.load(Ordering::SeqCst) / 1000,
            w.unproven.load(Ordering::SeqCst),
            if w.stopped.load(Ordering::SeqCst) {
                ", the writer has STOPPED"
            } else {
                ""
            },
        )
    }
    /// #7045: how many writes (kept words and changed states) wait for the writer; a stopping gateway waits for none
    /// within its drain.
    pub fn waiting(&self) -> u64 {
        if self.writing.stopped.load(Ordering::SeqCst) {
            return 0;
        }
        self.writing.waiting.load(Ordering::SeqCst)
    }
    /// Tests: waits until the writer has done every write handed to it, so a test's folder can be removed.
    #[cfg(test)]
    pub(crate) fn settled(&self) {
        for _ in 0..10_000 {
            if self.waiting() == 0 {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the kept-words writer did not finish within ten seconds");
    }
    /// Tests: once the writer has done every write handed to it, a copy of this runtime's folder `from` at `to`, for
    /// a second runtime to open as the next gateway would. A folder is never opened by two runtimes at once (#7147).
    #[cfg(test)]
    pub(crate) fn settled_copy(&self, from: &Path, to: &Path) -> PathBuf {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for f in std::fs::read_dir(from).unwrap() {
                let f = f.unwrap();
                if f.file_type().unwrap().is_dir() {
                    copy(&f.path(), &to.join(f.file_name()));
                } else {
                    std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
                }
            }
        }
        self.settled();
        let _ = std::fs::remove_dir_all(to);
        copy(from, to);
        to.to_path_buf()
    }
    /// Hands a job to the writer. A writer that has stopped is an error, logged each time: its words are gaps.
    fn hand(&self, gw: &Gateway, job: Job) -> bool {
        self.writing.waiting.fetch_add(1, Ordering::SeqCst);
        if self.writer.send(job).is_ok() {
            return true;
        }
        self.writing.waiting.fetch_sub(1, Ordering::SeqCst);
        (gw.log)(
            "error: the kept-words writer has stopped; a kept word is lost and counted as a gap",
        );
        false
    }
    /// `--bell-loopback` (local tests only): plain `http` to this machine's loopback may be registered. `grace`: how
    /// long a kept word waits for the Soul's own machine before its bell rings.
    pub fn bell_options(&self, loopback: bool, grace: Duration) {
        self.loopback.store(loopback, Ordering::Relaxed);
        self.grace_ms.store(
            grace.as_millis().try_into().unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
    }
    fn bells(&self) -> std::sync::MutexGuard<'_, Bells> {
        self.bells.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn notify(&self) {
        self.changed.send_modify(|n| *n = n.wrapping_add(1));
    }
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }
    fn authorized(&self, gw: &Gateway, grant: Grant) -> bool {
        let state = self.store();
        let Some(e) = state.entries().get(&grant.to_text()) else {
            return false;
        };
        e.until > now()
            && gw
                .tokens
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .stored()
                .any(|(g, _)| g == grant)
    }
    fn valid(&self, gw: &Gateway, grant: Grant) -> bool {
        self.authorized(gw, grant) && matches!(self.profile(grant), Profile::Available(_))
    }
    /// Called only after the socket's token was checked. No caller-selected recipient is accepted.
    pub fn register(
        self: &Arc<Self>,
        gw: &Arc<Gateway>,
        grant: Grant,
        hash: [u8; 32],
    ) -> io::Result<()> {
        if !matches!(grant, Grant::Actor(Actor::Soul(_))) {
            return Ok(());
        }
        self.store().register(&grant.to_text(), hash, now())?;
        self.start(gw, grant);
        Ok(())
    }
    pub fn renew_after_disconnect(&self, gw: &Gateway, grant: Grant) {
        if gw.connected(grant) == Some(false) && self.valid(gw, grant) {
            let hash = self.store().entries().get(&grant.to_text()).map(|e| e.hash);
            if let Some(hash) = hash {
                let _ = self.store().register(&grant.to_text(), hash, now());
            }
        }
    }
    pub fn restore(self: &Arc<Self>, gw: &Arc<Gateway>) {
        let grants: Vec<_> = self
            .store()
            .entries()
            .keys()
            .filter_map(|s| Grant::parse(s))
            .collect();
        for grant in grants {
            self.start(gw, grant);
        }
        // #9923: a file set aside holds a Soul's words, and goes when the last of them would have.
        let runtime = Arc::downgrade(self);
        tokio::spawn(async move {
            while let Some(next) = runtime
                .upgrade()
                .and_then(|r| r.store().let_unread_go(now()))
            {
                let left = u64::try_from(next.saturating_sub(now())).unwrap_or(0);
                tokio::time::sleep(Duration::from_millis(left.max(1_000))).await;
            }
        });
    }
    fn start(self: &Arc<Self>, gw: &Arc<Gateway>, grant: Grant) {
        if !self
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(grant.to_text())
        {
            return;
        }
        let (runtime, gw) = (self.clone(), gw.clone());
        tokio::spawn(async move {
            runtime.capture(&gw, grant).await;
            runtime
                .running
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&grant.to_text());
        });
    }
    pub fn frame(&self, gw: &Gateway, grant: Grant) -> Option<String> {
        if !self.valid(gw, grant) {
            return None;
        }
        let (mut frame, waits) = {
            let mut store = self.store();
            let frame = store.frame(&grant.to_text(), now()).ok()?;
            (frame, store.waits_for_writer())
        };
        if waits {
            self.hand(gw, Job::Flush);
        }
        let bell = self.bells().view(&grant.to_text(), now());
        if let Json::Obj(top) = &mut frame
            && let Some((_, Json::Obj(inbox))) = top.iter_mut().find(|(k, _)| k == "inbox")
        {
            inbox.push(("bell".into(), bell));
        }
        Some(frame.to_json())
    }
    /// The Soul's own client registers (`{"bell":{"url","key"}}`) or removes (`{"bell":null}`) its endpoint. Bound to
    /// the socket's own grant. `None`: not a bell message. Otherwise the answer for that socket alone, at once:
    /// `{"bellAnswer":{"bell":<view or null>}}` or `{"bellAnswer":{"refused":<reason>}}`.
    pub fn bell(&self, gw: &Gateway, grant: Grant, raw: &str) -> Option<String> {
        let v = json::parse(raw).ok()?;
        let b = v.get("bell")?;
        let answer = |r: Result<Json, &str>| {
            Json::object([(
                "bellAnswer",
                match r {
                    Ok(view) => Json::object([("bell", view)]),
                    Err(why) => Json::object([("refused", Json::s(why))]),
                },
            )])
            .to_json()
        };
        if !self.valid(gw, grant) {
            return Some(answer(Err("bell-unavailable")));
        }
        let g = grant.to_text();
        let mut bells = self.bells();
        let mut refused = None;
        if matches!(b, Json::Null) {
            if bells.remove(&g, now()).is_err() {
                refused = Some("bell-store-failed");
            }
        } else {
            let url = b.get("url").and_then(Json::str).unwrap_or("");
            let key = b
                .get("key")
                .and_then(Json::str)
                .and_then(|k| from_hex(k).ok())
                .and_then(|k| <[u8; 32]>::try_from(k).ok());
            match (
                bell::check_url(url, self.loopback.load(Ordering::Relaxed)),
                key,
            ) {
                (Ok(()), Some(key)) => {
                    if bells.set(&g, url.to_owned(), key, now()).is_err() {
                        refused = Some("bell-store-failed");
                    }
                }
                (Err(why), _) => refused = Some(why),
                (_, None) => refused = Some("bell-key-invalid"),
            }
        }
        let view = bells.view(&g, now());
        drop(bells);
        if let Some(why) = refused {
            return Some(answer(Err(why)));
        }
        self.notify();
        Some(answer(Ok(view)))
    }
    /// A word was kept. If the Soul has a bell and its own machine is away, ring once after the grace, unless a ring
    /// is already waiting or in flight: words that arrive meanwhile join it.
    fn ring(self: &Arc<Self>, gw: &Arc<Gateway>, grant: Grant) {
        let g = grant.to_text();
        if self.bells().get(&g).is_none() || gw.connected(grant) == Some(true) {
            return;
        }
        if !self
            .ringing
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(g.clone())
        {
            return;
        }
        let (runtime, gw) = (self.clone(), gw.clone());
        tokio::spawn(async move {
            let grace = Duration::from_millis(runtime.grace_ms.load(Ordering::Relaxed));
            let mut closing = gw.closing.subscribe();
            let sent = tokio::select! {
                _ = closing.changed() => None,
                kept = async { tokio::time::sleep(grace).await; runtime.deliver(&gw, grant).await } => kept,
            };
            runtime
                .ringing
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&g);
            // Words kept after the notice was sent get their own, within the budget.
            if let Some(sent) = sent
                && runtime.store().kept(&g) > sent
            {
                runtime.ring(&gw, grant);
            }
        });
    }
    /// One notice, charged once, up to [`bell::ATTEMPTS`] attempts. Returns the count it announced.
    async fn deliver(&self, gw: &Gateway, grant: Grant) -> Option<usize> {
        let g = grant.to_text();
        // The owner's own machine answered, or the Soul is no longer this gateway's to hold words for.
        if gw.connected(grant) == Some(true) || !self.valid(gw, grant) {
            return None;
        }
        let kept = self.store().kept(&g);
        if kept == 0 {
            return None;
        }
        let at = now();
        let (url, body, signature) = {
            let mut bells = self.bells();
            let mut b = bells.get(&g)?.clone();
            if !b.charge(at) {
                b.state = "wake-budget-exhausted".into();
                b.at = at;
                let _ = bells.save(&g, b);
                drop(bells);
                self.notify();
                return None;
            }
            let mut nonce = [0u8; 8];
            let _ = getrandom::fill(&mut nonce);
            let body = Json::object([
                ("version", Json::Int(1)),
                ("soul", Json::s(&g)),
                ("kept", Json::Int(kept as i128)),
                ("at", Json::Int(at.into())),
                (
                    "id",
                    Json::s(&format!("b_{}", replica::encode::to_hex(&nonce))),
                ),
            ])
            .to_json();
            let signature = b.sign(&body);
            let url = b.url.clone();
            let _ = bells.save(&g, b);
            (url, body, signature)
        };
        let mut state = String::from("unreachable");
        for attempt in 0..bell::ATTEMPTS {
            if attempt > 0 {
                tokio::time::sleep(bell::BACKOFF[attempt - 1]).await;
                if gw.connected(grant) == Some(true) {
                    break;
                }
            }
            let (u, b, s) = (url.clone(), body.clone(), signature.clone());
            let loopback = self.loopback.load(Ordering::Relaxed);
            state = tokio::task::spawn_blocking(move || bell::post(&u, &b, &s, loopback))
                .await
                .unwrap_or_else(|_| "unreachable".into());
            // Only a missing or overloaded answer is tried again; a refusal is the endpoint's word.
            let again = state == "unreachable"
                || state == "refused 408"
                || state == "refused 429"
                || state.starts_with("refused 5");
            if !again {
                break;
            }
        }
        let mut bells = self.bells();
        // Removed or replaced while it rang: that registration's result is not this one's.
        if let Some(mut b) = bells.get(&g).filter(|b| b.url == url).cloned() {
            b.state = state;
            b.at = now();
            let _ = bells.save(&g, b);
        }
        drop(bells);
        self.notify();
        Some(kept)
    }
    pub fn ack(&self, gw: &Gateway, grant: Grant, raw: &str) -> bool {
        let Ok(v) = json::parse(raw) else {
            return false;
        };
        let Some(a) = v.get("inboxAck") else {
            return false;
        };
        if !self.valid(gw, grant) {
            return true;
        }
        let Some(ids) = a.get("ids").and_then(Json::arr) else {
            return true;
        };
        if ids.len() > 64 {
            return true;
        }
        let ids: Option<Vec<_>> = ids
            .iter()
            .map(|v| v.str().filter(|s| s.len() <= 80).map(str::to_owned))
            .collect();
        if let Some(ids) = ids {
            let _ = self
                .store()
                .ack(&grant.to_text(), &ids, a.get("lossId").and_then(Json::str));
        }
        true
    }
    fn profile(&self, grant: Grant) -> Profile {
        // Only an explicit retirement revokes retention. Missing or unreadable exports
        // cannot authorize capture/delivery, and cannot prove that the Soul retired.
        use std::io::Read;
        let Ok(f) = std::fs::File::open(&self.profiles) else {
            return Profile::Unavailable;
        };
        const LIMIT: u64 = 4 * 1024 * 1024;
        if f.metadata().map_or(true, |m| m.len() > LIMIT) {
            return Profile::Unavailable;
        }
        let mut raw = String::new();
        if f.take(LIMIT + 1).read_to_string(&mut raw).is_err() || raw.len() as u64 > LIMIT {
            return Profile::Unavailable;
        }
        let mut name = String::new();
        for line in raw.lines() {
            let words: Vec<_> = line.split_whitespace().collect();
            if words.get(1).copied() != Some(grant.to_text().as_str()) {
                continue;
            }
            if words.first() == Some(&"retired") {
                return Profile::Retired;
            }
            if words.first() == Some(&"words") {
                let Some(hex) = words.get(2) else {
                    return Profile::Unavailable;
                };
                if *hex != "-" {
                    let Some(decoded) = from_hex(hex).ok().and_then(|b| String::from_utf8(b).ok())
                    else {
                        return Profile::Unavailable;
                    };
                    if decoded.len() > 256 {
                        return Profile::Unavailable;
                    }
                    name = decoded;
                }
            }
        }
        Profile::Available(name)
    }
    fn gap(&self, grant: Grant) {
        let changed = self.store().gap(&grant.to_text(), now());
        if changed {
            self.notify();
        }
    }
    /// #9515: the capture has every word said to this Soul until now: whom it hears for ([`heard_for`]) and the second it
    /// reached. Each was handed to the writer before, so what is written of it here never runs ahead of the words on
    /// disk.
    fn heard(&self, gw: &Arc<Gateway>, grant: Grant, reached: Option<([u8; 32], u64)>) {
        let at = now();
        let (changed, waits, reached) = {
            let mut store = self.store();
            if let Some((of, second)) = &reached {
                store.reached(&grant.to_text(), of, *second);
            }
            let changed = store.heard(&grant.to_text(), at).unwrap_or(false);
            let last = self.reached_at.load(Ordering::SeqCst);
            let due = !(0..REACHED_EVERY).contains(&at.saturating_sub(last));
            if due {
                self.reached_at.store(at, Ordering::SeqCst);
            }
            (
                changed,
                changed && store.waits_for_writer(),
                due.then(|| store.reached_now()),
            )
        };
        if let Some(reached) = reached {
            self.hand(gw, Job::Reached(gw.clone(), reached));
        }
        if waits {
            self.hand(gw, Job::Flush);
        }
        if changed {
            self.notify();
        }
    }
    /// #10063: whether the Soul has gone: no client of its own nor a page is signed in for it, for [`GONE_AFTER`]. Every
    /// sign-in and every leaving renews its entry ([`Store::register`]), but not a gateway that stops: after its restart
    /// a Soul that was here until then may count as gone at once, and its answer rests only until its client is back.
    fn gone(&self, gw: &Gateway, grant: Grant) -> bool {
        let until = self
            .store()
            .entries()
            .get(&grant.to_text())
            .map(|e| e.until);
        let left = until.map(|until| now().saturating_sub(until.saturating_sub(super::store::TTL)));
        !gw.holds_socket(&grant.key()) && left.is_some_and(|ms| ms >= GONE_AFTER)
    }
    /// #10063: whether the world's answer of whose body this is, given `at` (the steady clock, µs) on `connection`, still
    /// stands, so that it is not asked again: lately given, by the world connected now, for a Soul that has gone. A word
    /// for it is proven by itself all the same ([`Runtime::prove`]).
    pub(super) fn rests(&self, gw: &Gateway, grant: Grant, (at, connection): (u64, u64)) -> bool {
        crate::times::stamp().saturating_sub(at) < RESTS_FOR
            && connection == gw.link.asks_bodies().0
            && self.gone(gw, grant)
    }
    /// Tests: as if the Soul's last client had left `ms` ago.
    #[cfg(test)]
    pub(super) fn left(&self, grant: Grant, ms: i64) {
        let hash = self.store().entries()[&grant.to_text()].hash;
        let _ = self.store().register(&grant.to_text(), hash, now() - ms);
    }
    /// The capture's next beat.
    async fn beat(&self, every: &mut tokio::time::Interval) {
        #[cfg(test)]
        if let Some(beats) = self.beats.get() {
            return beats.next().await;
        }
        every.tick().await;
    }
    async fn capture(self: &Arc<Self>, gw: &Arc<Gateway>, grant: Grant) {
        let mut subscription: Option<(u64, tokio::sync::mpsc::Receiver<Vec<u8>>)> = None;
        let mut recipient: Option<Recipient> = None;
        let mut subscribed_stream = None;
        // #7104: addressed words whose proof of ownership the world has not answered yet.
        let mut waiting: Vec<Vec<u8>> = Vec::new();
        // #9515: the world second up to which every word reached the capture, and whether the world was asked for those
        // from it on. It says that it sent them before it sends its next counts: one that does not (an older world)
        // leaves a gap.
        let mut heard_to: Option<u64> = None;
        let mut owed = false;
        // After [`TRIES`] in turn that got no further they are not asked for again.
        let mut tries = Tries::default();
        // Whether a capture has begun here: the first one goes on from where the gateway before this one had heard to.
        let mut begun = false;
        // Whom it hears for now.
        let mut hears_for = None;
        // #10063: when, and on which connection, the world gave the answer that may stand ([`Runtime::rests`]): a proof,
        // or that the Soul has no body when it had none as it went. A body that disappears later may be back by an undo:
        // that is asked every beat. (One a creator removed while the Soul's client was here, and brings back once it has
        // gone, is found when the answer has stood its time: words said to it before are a gap.)
        let mut answered: Option<(u64, u64)> = None;
        let mut went_without = false;
        let mut metadata_available = false;
        let mut closing = gw.closing.subscribe();
        let mut retry = tokio::time::interval(Duration::from_secs(2));
        loop {
            if gw.connected(grant) == Some(true) {
                let renewal = self
                    .store()
                    .entries()
                    .get(&grant.to_text())
                    .filter(|e| e.until.saturating_sub(now()) < super::store::TTL / 2)
                    .map(|e| e.hash);
                if let Some(hash) = renewal {
                    let _ = self.store().register(&grant.to_text(), hash, now());
                }
            }
            let profile = self.profile(grant);
            if !self.authorized(gw, grant) || matches!(profile, Profile::Retired) {
                if let Some((n, _)) = subscription.take() {
                    gw.views.end(n);
                }
                let _ = self.store().remove(&grant.to_text());
                let _ = self.bells().forget(&grant.to_text());
                break;
            }
            let available = matches!(profile, Profile::Available(_));
            if available && !metadata_available {
                self.notify(); // Retry delivery after an unavailable export recovers.
            }
            metadata_available = available;
            if !available {
                if let Some((n, _)) = subscription.take() {
                    gw.views.end(n);
                }
                recipient = None;
                answered = None;
                waiting.clear();
                heard_to = None;
                owed = false;
                self.gap(grant);
            }
            tokio::select! {
                _ = closing.changed() => break,
                _ = self.beat(&mut retry) => {
                    let profile = self.profile(grant);
                    let unchanged = match (&profile, &recipient) {
                        (Profile::Available(name), Some(r)) => r.name == name.trim() && subscription.is_some(),
                        (Profile::Available(_), None) => true,
                        _ => false,
                    };
                    if unchanged && waiting.is_empty() && answered.is_some_and(|a| self.rests(gw, grant, a)) {
                        continue;
                    }
                    let asked = (crate::times::stamp(), gw.link.asks_bodies().0);
                    let owner = match profile { Profile::Available(name) => self.resolve(gw,grant,&name,0).await, _ => Owner::Refused };
                    went_without = match owner {
                        Owner::Proven(..) => false,
                        Owner::Bodiless => went_without || !self.gone(gw, grant),
                        _ => went_without,
                    };
                    let stands = matches!(owner, Owner::Proven(..)) || matches!(owner, Owner::Bodiless) && went_without;
                    answered = stands.then_some(asked);
                    match owner {
                        Owner::Proven(r,stream,sealed) => {
                            let same = recipient.as_ref().is_some_and(|old| old.body == r.body && old.name == r.name) && subscribed_stream == Some(stream);
                            // #7104: words that waited on an unanswered proof are kept once the world proves the body
                            // at or past the newest of them.
                            if same && waiting.iter().filter_map(|i| source_sequence(i)).max().is_some_and(|n| n <= sealed) && self.valid(gw,grant) {
                                self.hand_waiting(gw,grant,&r,&stream,&mut waiting);
                            }
                            if !same || subscription.is_none() {
                                if let Some((n,_)) = subscription.take() { gw.views.end(n); self.gap(grant); }
                                if !same {
                                    if !waiting.is_empty() { waiting.clear(); self.gap(grant); }
                                    // Another body, or another world's seconds: what was owed is not asked of it.
                                    let owing = std::mem::take(&mut owed);
                                    if heard_to.take().is_some() || owing { self.gap(grant); }
                                    tries.anew();
                                    let of = heard_for(&stream, &r);
                                    hears_for = Some(of);
                                    if !std::mem::replace(&mut begun, true) {
                                        let from = self.store().resume(&grant.to_text(), &of, now());
                                        if !matches!(from, Some((_, true))) { self.gap(grant); }
                                        heard_to = from.map(|(second, _)| second);
                                    }
                                }
                                subscription = Some(gw.views.subscribe_inbox(r.request(), &crate::views::audiences(grant), heard_to));
                                owed = heard_to.is_some();
                                tries.ask(heard_to);
                                recipient = Some(r);
                                subscribed_stream = Some(stream);
                            }
                        },
                        // #7104: an ask the world did not answer is not a "no". The capture keeps its subscription;
                        // words said meanwhile wait for the next proof.
                        Owner::Unanswered => {}
                        Owner::Refused | Owner::Bodiless => {
                            if let Some((n,_)) = subscription.take() { gw.views.end(n); }
                            recipient = None; waiting.clear(); heard_to = None; owed = false; self.gap(grant);
                        }
                    }
                }
                frame = async { match &mut subscription { Some((_,rx)) => rx.recv().await, None => std::future::pending().await } } => {
                    // #7045: every item already queued is taken with it, and ownership is proven once for them all,
                    // at the newest one's sequence: a proof for each kept the queue waiting while it filled.
                    let mut frames: Vec<Vec<u8>> = frame.into_iter().collect();
                    let mut ended = frames.is_empty();
                    if let Some((_, rx)) = &mut subscription {
                        loop {
                            match rx.try_recv() {
                                Ok(f) => frames.push(f),
                                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => { ended = true; break }
                            }
                        }
                    }
                    if let Some(r) = &recipient {
                        // First discard everything except addressed candidates; ordinary scene detail is never stored.
                        // One whose sequence cannot be read can never be proven at its version: it is a gap.
                        let dummy = Hash::of(Purpose::Header,b"candidate");
                        let before = waiting.len();
                        let mut whole = false;
                        for frame in &frames {
                            let Some(item) = source_item(frame) else { self.gap(grant); continue };
                            match sent_again(&item) {
                                Some(Again::Asked) => {
                                    (owed, whole) = (true, false);
                                    self.store().behind(&grant.to_text());
                                }
                                // Kept at once: this capture may be let go before the end, and the next one asks only
                                // for what came after. The rest of them are still owed.
                                Some(Again::Lost) => self.gap(grant),
                                Some(Again::Sent { whole }) => {
                                    owed = false;
                                    if !whole { self.gap(grant); }
                                }
                                None => {}
                            }
                            if let Some(second) = crate::views::counted(&item) {
                                if std::mem::take(&mut owed) { self.gap(grant); }
                                // A world back from an older state is before the second already heard: what it says until
                                // then is new. An entry of the second before may follow the first of the next, no older.
                                if heard_to.is_some_and(|to| second.saturating_add(1) < to) {
                                    self.gap(grant);
                                    tries.anew();
                                }
                                heard_to = Some(second);
                                whole = true;
                            }
                            if r.extract(&dummy,&item).is_some() {
                                // Words come in the order they were said: this one's second is reached.
                                heard_to = heard_to.max(heard_to.and(source_second(&item)));
                                match source_sequence(&item) {
                                    Some(n) => {
                                        tries.word(n);
                                        waiting.push(item);
                                    }
                                    None => self.gap(grant),
                                }
                            }
                        }
                        if waiting.len() > before {
                            self.prove(gw,grant,r,subscribed_stream,&mut waiting).await;
                            answered = None; // whatever it found, the next beat asks
                        }
                        // Not while a word still waits for its proof.
                        if whole && waiting.is_empty() { self.heard(gw, grant, hears_for.zip(heard_to)); }
                    }
                    // Let go for a full queue: the next beat subscribes again, and is sent what was said meanwhile.
                    if ended {
                        subscription = None;
                        self.store().behind(&grant.to_text());
                        if tries.let_go(owed, heard_to) { heard_to = None; }
                        if heard_to.is_none() { self.gap(grant); }
                    }
                }
            }
        }
        if let Some((n, _)) = subscription {
            gw.views.end(n);
        }
    }
    /// Proves ownership once for every addressed word waiting, at the newest one's sequence, and hands them to the
    /// writer. #7104: when the world does not answer, they keep waiting for the next proof (this one's next word, or
    /// the next beat's); when it answers that this body is not the Soul's, they are a gap.
    async fn prove(
        &self,
        gw: &Arc<Gateway>,
        grant: Grant,
        r: &Recipient,
        stream: Option<Hash>,
        waiting: &mut Vec<Vec<u8>>,
    ) {
        let Some(newest) = waiting.iter().filter_map(|i| source_sequence(i)).max() else {
            return;
        };
        let owner = self.resolve(gw, grant, &r.name, newest).await;
        if !self.valid(gw, grant) {
            waiting.clear();
            return;
        }
        match owner {
            Owner::Proven(checked, s, _) if checked.body == r.body && stream == Some(s) => {
                self.hand_waiting(gw, grant, &checked, &s, waiting);
            }
            Owner::Unanswered => self.let_go(gw, grant, waiting),
            _ => {
                waiting.clear();
                self.gap(grant);
            }
        }
    }
    /// #7104: past [`WAITING`], the oldest words waiting for a proof are let go, and recorded: as overflow for this Soul,
    /// which its client reads as words lost, and in the gauge.
    fn let_go(&self, gw: &Gateway, grant: Grant, waiting: &mut Vec<Vec<u8>>) {
        let over = waiting.len().saturating_sub(WAITING);
        if over == 0 {
            return;
        }
        waiting.drain(..over);
        self.writing
            .unproven
            .fetch_add(over as u64, Ordering::SeqCst);
        let waits = {
            let mut store = self.store();
            let _ = store.let_go(&grant.to_text(), over as u64, now());
            store.waits_for_writer()
        };
        if waits {
            self.hand(gw, Job::Flush);
        }
        self.notify();
    }
    fn hand_waiting(
        &self,
        gw: &Arc<Gateway>,
        grant: Grant,
        checked: &Recipient,
        stream: &Hash,
        waiting: &mut Vec<Vec<u8>>,
    ) {
        for item in waiting.drain(..) {
            if let Some(item) = checked.extract(stream, &item)
                && !self.hand(
                    gw,
                    Job::Word(gw.clone(), grant, item, tokio::runtime::Handle::current()),
                )
            {
                self.gap(grant);
            }
        }
    }
    /// Whose body, asked of the world under this grant ([`wire::BODIES`], #9509): one question, however large the world.
    /// The world finds the records by its links and withholds as it does any; that one of them alone is this Soul's
    /// public body is judged here. No public speech stream is read. Ownership must be proven at least as recently as the
    /// candidate event before it can be retained; a stale seal fails closed.
    async fn resolve(&self, gw: &Gateway, grant: Grant, name: &str, minimum: u64) -> Owner {
        let met = Met::default();
        match tokio::time::timeout(
            Duration::from_secs(5),
            self.resolve_inner(gw, grant, name, minimum, &met),
        )
        .await
        {
            Ok(Some((r, stream, sealed))) => Owner::Proven(r, stream, sealed),
            Ok(None) if met.unanswered.load(Ordering::Relaxed) => Owner::Unanswered,
            Ok(None) if met.bodiless.load(Ordering::Relaxed) => Owner::Bodiless,
            Ok(None) => Owner::Refused,
            Err(_) => Owner::Unanswered,
        }
    }
    /// `met` says when the world did not answer an ask: the `None` that follows is not a "no".
    async fn resolve_inner(
        &self,
        gw: &Gateway,
        grant: Grant,
        name: &str,
        minimum: u64,
        met: &Met,
    ) -> Option<Proof> {
        let Ok(_permit) = self.reads.acquire().await else {
            met.unanswered.store(true, Ordering::Relaxed);
            return None;
        };
        let (connection, asks) = gw.link.asks_bodies();
        if asks {
            let asked = self.ask_bodies(gw, grant, name, minimum, met).await;
            if let Ok(proof) = asked {
                return proof;
            }
            gw.link.no_bodies(connection);
        }
        self.read_whole(gw, grant, name, minimum, met).await
    }
    /// The proof by [`wire::BODIES`] (#9509), or [`NoSuchAsk`] from an older world, which refuses the question as none it
    /// knows. A refusal under any other name proves nothing.
    async fn ask_bodies(
        &self,
        gw: &Gateway,
        grant: Grant,
        name: &str,
        minimum: u64,
        met: &Met,
    ) -> Result<Option<Proof>, NoSuchAsk> {
        let (cursor, records) = loop {
            let ask = BTreeMap::from([(wire::BODIES, Value::Uint(1))]);
            let Some(raw) = gw.link.passive(grant, ask).await else {
                met.unanswered.store(true, Ordering::Relaxed);
                return Ok(None);
            };
            let answer = decode(&raw).ok().map(|d| d.value);
            let Some(answer) = answer.as_ref().and_then(map) else {
                return Ok(None);
            };
            if matches!(answer.get(&wire::REFUSED), Some(Value::Text(why)) if why.as_str() == "sync-ask")
            {
                return Err(NoSuchAsk);
            }
            let at = answer.get(&1).and_then(crate::resume::Cursor::from_value);
            let (Some(at), Some(records)) = (at, answer.get(&wire::BODIES).and_then(array)) else {
                return Ok(None);
            };
            if at.sequence < minimum {
                // As in [`Runtime::read_whole`]: the world's next seal is waited for, within the enclosing deadline.
                tokio::time::sleep(Duration::from_millis(250)).await;
                continue;
            }
            break (at, records.to_vec());
        };
        met.bodiless.store(records.is_empty(), Ordering::Relaxed);
        let one = one_body(grant, name, &records);
        Ok(one.and_then(|r| Some((r, stream_of(&cursor)?, cursor.sequence))))
    }
    /// The proof an older world can give, one that knows no [`wire::BODIES`]: every record it has, read down from its
    /// root. A new gateway stands beside such a world while worlds are moved to a build, or back, one by one. To be
    /// deleted once no such world can be switched to.
    async fn read_whole(
        &self,
        gw: &Gateway,
        grant: Grant,
        name: &str,
        minimum: u64,
        met: &Met,
    ) -> Option<Proof> {
        let asked = |raw: Option<Vec<u8>>| {
            if raw.is_none() {
                met.unanswered.store(true, Ordering::Relaxed);
            }
            raw
        };
        let (cursor, hashes) = loop {
            let raw = asked(
                gw.link
                    .passive(grant, BTreeMap::from([(wire::IDS, Value::Array(vec![]))]))
                    .await,
            )?;
            let root = decode(&raw).ok()?.value;
            let root = map(&root)?;
            let cursor = crate::resume::Cursor::from_value(root.get(&1)?)?;
            if cursor.sequence < minimum {
                // The view tier may publish before the sync tier's next 250 ms seal. Retain the bounded candidate
                // while waiting for ownership at its version; the enclosing deadline still fails closed.
                tokio::time::sleep(Duration::from_millis(250)).await;
                continue;
            }
            let (_, hashes) = replica::sync::read_hashes(root).ok()?;
            break (cursor, hashes);
        };
        let stream = stream_of(&cursor)?;
        let mut queue: VecDeque<_> = hashes.into_iter().flatten().collect();
        let mut seen = BTreeSet::new();
        let mut bytes = 0usize;
        let mut found = None;
        while !queue.is_empty() {
            if seen.len() > 16_384 || bytes > 16 * 1024 * 1024 {
                return None;
            }
            let mut batch = Vec::new();
            while batch.len() < 64
                && let Some(h) = queue.pop_front()
            {
                if seen.insert(h.clone()) {
                    batch.push(h);
                }
            }
            if batch.is_empty() {
                continue;
            }
            let raw = asked(
                gw.link
                    .passive(
                        grant,
                        BTreeMap::from([(
                            wire::RECORDS,
                            Value::Array(batch.iter().cloned().map(Value::Bytes).collect()),
                        )]),
                    )
                    .await,
            )?;
            let v = decode(&raw).ok()?.value;
            let records = replica::sync::read_records(map(&v)?).ok()?;
            if records.len() != batch.len() {
                return None;
            }
            for (hash, record) in batch.iter().zip(records) {
                bytes += record.len();
                if record.is_empty() {
                    continue;
                }
                let v = decode(&record).ok()?.value;
                let m = map(&v)?;
                // Only public body ownership can establish an inbox recipient.
                let public =
                    matches!(m.get(&5),Some(Value::Map(a)) if a.get(&1)==Some(&Value::Uint(1)));
                let purpose = if public {
                    Purpose::StatePublic
                } else {
                    Purpose::StatePrivate
                };
                if Hash::of(purpose, &record).to_bytes() != *hash {
                    return None;
                }
                if public && let Some(r) = Recipient::from_record(grant, name, &record) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(r);
                }
                if let Some(children) = m.get(&10).and_then(array) {
                    for child in children {
                        if let Value::Bytes(h) = child {
                            queue.push_back(h.clone());
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
        found.map(|r| (r, stream, cursor.sequence))
    }
}
/// What a proof of ownership gives: the recipient, the stream it was proven on, and the sequence the world had sealed.
type Proof = (Recipient, Hash, u64);
/// The world knows no such question ([`wire::BODIES`]): an older build.
struct NoSuchAsk;
/// The one body of `records` that is public and tied to the grant's Soul alone; none when there are two, or a record
/// does not read.
fn one_body(grant: Grant, name: &str, records: &[Value]) -> Option<Recipient> {
    let mut found = None;
    for record in records {
        let Value::Bytes(record) = record else {
            return None;
        };
        let v = decode(record).ok()?.value;
        // Only public body ownership can establish an inbox recipient.
        let public =
            matches!(map(&v)?.get(&5), Some(Value::Map(a)) if a.get(&1) == Some(&Value::Uint(1)));
        if public && let Some(r) = Recipient::from_record(grant, name, record) {
            if found.is_some() {
                return None;
            }
            found = Some(r);
        }
    }
    found
}
/// The stream a cursor is of.
fn stream_of(cursor: &crate::resume::Cursor) -> Option<Hash> {
    let of = Value::Array(vec![
        cursor.place.0.clone(),
        cursor.place.1.clone(),
        Value::Uint(cursor.epoch),
    ]);
    Some(Hash::of(Purpose::Header, &encode(&of).ok()?))
}
fn now() -> i64 {
    i64::try_from(crate::unix_ms()).unwrap_or(i64::MAX)
}
fn source_item(frame: &[u8]) -> Option<Vec<u8>> {
    let v = decode(frame).ok()?.value;
    match map(&v)?.get(&crate::views::ITEM)? {
        Value::Bytes(b) => Some(b.clone()),
        _ => None,
    }
}
/// #9515: what is said of the words addressed to a capture since a gap.
enum Again {
    /// The gateway asked the world for them (`{1: 12}`, its own item).
    Asked,
    /// The world no longer has some of them (`{1: 13}`). What it has comes first, and then [`Again::Sent`].
    Lost,
    /// The world has sent them again (`{1: 12, 3: 1}`), or those it still had (`{1: 12, 3: 0}`).
    Sent { whole: bool },
}
fn sent_again(item: &[u8]) -> Option<Again> {
    let v = decode(item).ok()?.value;
    let m = map(&v)?;
    match (m.get(&1)?, m.get(&3)) {
        (Value::Uint(12), None) => Some(Again::Asked),
        (Value::Uint(12), Some(all)) => Some(Again::Sent {
            whole: all == &Value::Uint(1),
        }),
        (Value::Uint(13), _) => Some(Again::Lost),
        _ => None,
    }
}
/// The kept-words writer (#7045): takes every job waiting, keeps the words with one write and sync for each changed
/// file, after the store's lock is let go, then rings each recipient's bell (on the runtime its word came from) or
/// counts its gap, and tells the sockets.
fn write_kept(
    runtime: std::sync::Weak<Runtime>,
    jobs: std::sync::mpsc::Receiver<Job>,
    writing: &Writing,
) {
    while let Ok(first) = jobs.recv() {
        let burst: Vec<Job> = std::iter::once(first).chain(jobs.try_iter()).collect();
        let Some(runtime) = runtime.upgrade() else {
            return;
        };
        let jobs_in_burst = burst.len() as u64;
        let (mut kept, mut to, mut reached) = (Vec::new(), Vec::new(), None);
        for job in burst {
            match job {
                Job::Word(gw, grant, item, handle) => {
                    kept.push((grant.to_text(), item));
                    to.push((gw, grant, handle));
                }
                Job::Flush => {}
                Job::Reached(gw, taken) => reached = Some((gw, taken)),
            }
        }
        let words = kept.len() as u64;
        writing.largest.fetch_max(words, Ordering::SeqCst);
        let started = crate::times::stamp();
        let (stored, flush) = runtime.store().put_burst(kept, now());
        let failed = flush.write();
        let took = crate::times::stamp().saturating_sub(started);
        writing.slowest_us.fetch_max(took, Ordering::SeqCst);
        if !failed.is_empty() {
            runtime.store().unwritten(failed.iter().cloned());
        }
        if let Some((gw, reached)) = reached {
            // #9515: every word before it is on disk now, but for a Soul whose word or file could not be kept.
            let refused = stored.iter().filter(|(_, ok)| !ok).map(|(g, _)| g);
            let behind = failed.iter().chain(refused).cloned().collect();
            if let Err(e) = reached.write(&behind) {
                (gw.log)(&format!(
                    "error: how far each away Soul's words were heard is not written ({}): a gateway started now asks for more again, or counts a gap",
                    e.kind()
                ));
            }
        }
        for ((gw, grant, handle), (recipient, ok)) in to.into_iter().zip(stored) {
            let _on = handle.enter();
            if ok && !failed.contains(&recipient) {
                runtime.ring(&gw, grant);
            } else {
                runtime.gap(grant);
            }
        }
        if words > 0 {
            runtime.notify();
        }
        writing.waiting.fetch_sub(jobs_in_burst, Ordering::SeqCst);
    }
}

fn source_sequence(item: &[u8]) -> Option<u64> {
    // The effect carries the envelope sequence directly in field 1.
    match source_entry(item)?.remove(&1)? {
        Value::Uint(n) => Some(n),
        _ => None,
    }
}
/// The world second before the one an entry was said in, all of which came before it (#9515).
fn source_second(item: &[u8]) -> Option<u64> {
    // The envelope's time, in microseconds, is the effect's field 2.
    match source_entry(item)?.remove(&2)? {
        Value::Uint(at) => (at / SAMPLE_US.unsigned_abs()).checked_sub(1),
        _ => None,
    }
}
fn source_entry(item: &[u8]) -> Option<BTreeMap<u64, Value>> {
    let v = decode(item).ok()?.value;
    let Value::Bytes(entry) = map(&v)?.get(&2)? else {
        return None;
    };
    match decode(entry).ok()?.value {
        Value::Map(m) => Some(m),
        _ => None,
    }
}

#[cfg(test)]
#[path = "inbox_bell_tests.rs"]
mod bell_tests;

#[cfg(test)]
mod retention_tests {
    use super::*;
    use crate::inbox::{Item, Kind};
    use crate::token::{Token, Tokens};
    use replica::ids::{Id, Scope};

    fn fixture(label: &str) -> (PathBuf, Arc<Runtime>, Arc<Gateway>, Grant, Token) {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local/inbox-5751")
            .join(label);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let grant = Grant::Actor(Actor::Soul(Id::new(Scope([5; 16]), 1).unwrap()));
        let token = Token::issue(grant).unwrap();
        let mut tokens = Tokens::default();
        tokens.add(grant, token.hash());
        let gw = Gateway::new(tokens, vec![], Arc::new(|_| {}));
        let runtime = Runtime::open(path.join("inbox"), path.join("profiles")).unwrap();
        std::fs::write(
            &runtime.profiles,
            format!("words {} 416461\n", grant.to_text()),
        )
        .unwrap();
        runtime
            .store()
            .register(&grant.to_text(), token.hash(), now())
            .unwrap();
        for (id, words) in [
            ("retained", "kept words".into()),
            ("overflow", "x".repeat(4097)),
        ] {
            runtime
                .store()
                .put(
                    &grant.to_text(),
                    Item {
                        id: id.into(),
                        kind: Kind::Whisper,
                        speaker: Id::new(Scope([6; 16]), 1).unwrap(),
                        words: Some(words),
                        said_at: now(),
                        invitation: None,
                    },
                    now(),
                )
                .unwrap();
        }
        (path, runtime, gw, grant, token)
    }
    /// #9515: what was heard is noted for the world, the body and the name it was heard for.
    #[test]
    fn i9515_heard_for_one_is_not_heard_for_another() {
        let id = |n| Id::new(Scope([4; 16]), n).unwrap();
        let soul = |body, name: &str| Recipient {
            principal: id(1),
            body: id(body),
            name: name.into(),
        };
        let world = |name: &[u8]| Hash::of(Purpose::Fixture, name);
        let one = heard_for(&world(b"a"), &soul(2, "Ada"));
        assert_eq!(one, heard_for(&world(b"a"), &soul(2, "Ada")));
        for other in [
            heard_for(&world(b"b"), &soul(2, "Ada")),
            heard_for(&world(b"a"), &soul(3, "Ada")),
            heard_for(&world(b"a"), &soul(2, "Eve")),
        ] {
            assert_ne!(one, other);
        }
    }
    /// #9515: a capture let go again and again in one long second of words gives none of them up while each try brings
    /// some; it gives up after [`TRIES`] in turn that brought nothing.
    #[test]
    fn i9515_a_try_that_brings_a_word_starts_the_count_anew() {
        let mut tries = Tries::default();
        let second = Some(7);
        for n in 0..u64::from(TRIES) * 3 {
            tries.ask(second);
            // What it had is sent again first, then one it had not.
            (0..=n).for_each(|had| tries.word(had));
            assert!(!tries.let_go(true, second), "try {n} brought a word");
        }
        // The same words again, and nothing new.
        for n in 1..=TRIES {
            tries.ask(second);
            tries.word(0);
            assert_eq!(tries.let_go(true, second), n == TRIES, "try {n}");
        }
        // A later second is further too, and so is a word of a world whose sequences begin again.
        for n in 0..u64::from(TRIES) * 2 {
            tries.ask(Some(n));
            assert!(!tries.let_go(true, Some(n + 1)));
        }
        for _ in 1..TRIES {
            tries.ask(second);
            assert!(!tries.let_go(true, second));
        }
        tries.anew();
        tries.ask(second);
        tries.word(0);
        assert!(!tries.let_go(true, second));
        // Nothing owed is nothing given up.
        for _ in 0..TRIES * 2 {
            tries.ask(second);
            assert!(!tries.let_go(false, second));
        }
    }
    /// #9509: a proof is one question, for the bodies of the Soul the token names, and proves only one clear answer:
    /// one public body tied to that Soul alone. None, another's, two, one that is not public, one tied to two Souls, an
    /// refusal and an answer of another shape prove nothing; one sealed before the word is asked again. An older world,
    /// which refuses the question as none it knows, is read whole as before, up to its 16,384 records, and is asked anew
    /// at the next connection.
    #[tokio::test]
    async fn a_body_is_proven_by_one_clear_answer_to_one_question() {
        use replica::ids::Version;
        use std::sync::atomic::AtomicU64;
        let (path, runtime, gw, grant, _) = fixture("whose-body");
        let Grant::Actor(Actor::Soul(me)) = grant else {
            unreachable!()
        };
        let other = Id::new(Scope([5; 16]), 2).unwrap();
        let body = |n, owners: &[Id], audience: Value| {
            let body = Id::new(Scope([6; 16]), n).unwrap();
            let links = (owners.iter().enumerate())
                .map(|(k, owner)| {
                    let link = replica::effects::LinkState {
                        ty: replica::encode::Name::new("souls:body-of").unwrap(),
                        ends: [body, *owner],
                        owner: replica::world_model::End::First,
                        audience: replica::world_model::Audience::Everyone,
                    };
                    let id = Id::new(Scope([8; 16]), n * 10 + k as u64).unwrap();
                    Value::Array(vec![id.to_value(), link.to_value()])
                })
                .collect();
            let record = Value::Map(BTreeMap::from([
                (1, body.to_value()),
                (
                    2,
                    Value::Text(replica::encode::Name::new("test:human").unwrap()),
                ),
                (5, Value::Map(BTreeMap::from([(1, audience)]))),
                (6, Value::Map(BTreeMap::new())),
                (9, Value::Array(links)),
            ]));
            Value::Bytes(encode(&record).unwrap())
        };
        let everyone = || Value::Uint(1);
        let mine = |n| body(n, &[me], everyone());
        let given = |records| BTreeMap::from([(wire::BODIES, Value::Array(records))]);
        let refusal = |why| Value::Text(replica::encode::Name::new(why).unwrap());
        let cases = [
            ("its body", given(vec![mine(1)]), true),
            (
                "its body beside another's",
                given(vec![mine(1), body(2, &[other], everyone())]),
                true,
            ),
            ("none", given(vec![]), false),
            (
                "another's",
                given(vec![body(1, &[other], everyone())]),
                false,
            ),
            ("two of its own", given(vec![mine(1), mine(2)]), false),
            (
                "one tied to two Souls",
                given(vec![body(1, &[me, other], everyone())]),
                false,
            ),
            (
                "one not public",
                given(vec![body(1, &[me], Value::Uint(2))]),
                false,
            ),
            (
                "bytes that do not read",
                given(vec![Value::Bytes(vec![0xff])]),
                false,
            ),
            ("no records", given(vec![Value::Uint(3)]), false),
            ("no list", BTreeMap::from([(wire::BODIES, mine(1))]), false),
            (
                "a refusal",
                BTreeMap::from([(wire::REFUSED, refusal("sync-other"))]),
                false,
            ),
        ];
        let answer = Arc::new(Mutex::new(BTreeMap::new()));
        let (asks, sealed) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(100)));
        // An older world: its records by hash, the root's hash, and how many records were read.
        type Older = (BTreeMap<Vec<u8>, Vec<u8>>, Vec<u8>);
        // Behind an `Arc`: the world takes it at each question, and 16,500 records copied each time ran past the 5 s the
        // runtime waits (#11517).
        let older: Arc<Mutex<Option<Arc<Older>>>> = Arc::new(Mutex::new(None));
        let (read, gone) = (
            Arc::new(AtomicU64::new(0)),
            Arc::new(tokio::sync::Notify::new()),
        );
        // #7515: the socket in the system's temporary folder, never under the checkout, whose path can be too long.
        let socket = std::env::temp_dir().join(format!("souls-i9509-{}", std::process::id()));
        let _ = std::fs::remove_file(&socket);
        let listener = tokio::net::UnixListener::bind(&socket).unwrap();
        let (says, counted, version) = (answer.clone(), asks.clone(), sealed.clone());
        let (old, records_read, leaves) = (older.clone(), read.clone(), gone.clone());
        let world = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut socket, _)) = listener.accept().await {
                loop {
                    let len = tokio::select! {
                        len = socket.read_u32() => len,
                        () = leaves.notified() => break,
                    };
                    let Ok(len) = len else { break };
                    let mut raw = vec![0; len as usize];
                    socket.read_exact(&mut raw).await.unwrap();
                    let Value::Map(m) = decode(&raw).unwrap().value else {
                        continue;
                    };
                    let Some(n) = m.get(&wire::ASK) else { continue };
                    assert_eq!(
                        m.get(&wire::ACTOR),
                        Some(&Value::Bytes(grant.key())),
                        "for the token's Soul"
                    );
                    let mut reply = BTreeMap::from([(wire::ASK, n.clone())]);
                    let older = old.lock().unwrap().clone();
                    if m.contains_key(&wire::BODIES) {
                        assert_eq!(m.len(), 3, "and nothing else is asked");
                        counted.fetch_add(1, Ordering::SeqCst);
                        let refused = BTreeMap::from([(wire::REFUSED, refusal("sync-ask"))]);
                        reply.extend(match older {
                            Some(_) => refused,
                            None => says.lock().unwrap().clone(),
                        });
                    } else if let Some((records, root)) = older.as_deref() {
                        if let Some(Value::Array(hashes)) = m.get(&wire::RECORDS) {
                            records_read.fetch_add(hashes.len() as u64, Ordering::SeqCst);
                            let given = |h: &Value| match h {
                                Value::Bytes(h) => Value::Bytes(records[h].clone()),
                                _ => panic!("a hash"),
                            };
                            let given = hashes.iter().map(given).collect();
                            reply.insert(wire::RECORDS, Value::Array(given));
                        } else {
                            reply.insert(wire::SCOPE, Value::Array(vec![other.to_value()]));
                            let root = Value::Bytes(root.clone());
                            reply.insert(wire::IDS, Value::Array(vec![root]));
                        }
                    } else {
                        panic!("a world that answers whose body is not read whole")
                    }
                    if !reply.contains_key(&wire::REFUSED) {
                        let at = Version {
                            lineage: Scope([7; 16]),
                            zone: other,
                            epoch: 1,
                            sequence: version.load(Ordering::SeqCst),
                        };
                        reply.insert(1, at.to_value());
                    }
                    let out = encode(&Value::Map(reply)).unwrap();
                    socket.write_u32(out.len() as u32).await.unwrap();
                    socket.write_all(&out).await.unwrap();
                }
            }
        });
        let link = tokio::spawn(crate::world_link::run(gw.clone(), socket.clone()));
        *answer.lock().unwrap() = given(vec![mine(1)]);
        for _ in 0..200 {
            if let Owner::Proven(..) = runtime.resolve(&gw, grant, "words", 0).await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        for (what, says, proven) in cases {
            *answer.lock().unwrap() = says;
            let before = asks.load(Ordering::SeqCst);
            match runtime.resolve(&gw, grant, "words", 100).await {
                Owner::Proven(r, _, at) => {
                    assert!(proven, "{what} proves nothing");
                    assert_eq!((r.principal, at), (me, 100), "{what}");
                }
                Owner::Refused => assert!(!proven && what != "none", "{what}"),
                Owner::Bodiless => assert_eq!(what, "none"),
                Owner::Unanswered => panic!("{what} was answered"),
            }
            assert_eq!(
                asks.load(Ordering::SeqCst),
                before + 1,
                "{what}: one question"
            );
        }
        // Sealed before the word: asked again until the world has sealed it.
        *answer.lock().unwrap() = given(vec![mine(1)]);
        let before = asks.load(Ordering::SeqCst);
        let later = async {
            tokio::time::sleep(Duration::from_millis(600)).await;
            sealed.store(101, Ordering::SeqCst);
        };
        let (owner, ()) = tokio::join!(runtime.resolve(&gw, grant, "words", 101), later);
        assert!(matches!(owner, Owner::Proven(_, _, 101)));
        assert!(asks.load(Ordering::SeqCst) > before + 1);
        // Older worlds: the Soul's body under a root beside `beside` other things; one of them past what is read.
        let whole = |beside: u64| {
            let mut records = BTreeMap::new();
            let mut under = |record: Value| {
                let Value::Bytes(record) = record else {
                    unreachable!()
                };
                let hash = Hash::of(Purpose::StatePublic, &record).to_bytes();
                records.insert(hash.clone(), record);
                Value::Bytes(hash)
            };
            let mut children = vec![under(mine(1))];
            children.extend((0..beside).map(|n| under(body(10 + n, &[], everyone()))));
            let Value::Bytes(root) = body(2, &[], everyone()) else {
                unreachable!()
            };
            let Value::Map(mut root) = decode(&root).unwrap().value else {
                unreachable!()
            };
            root.insert(10, Value::Array(children));
            let Value::Bytes(root) = under(Value::Bytes(encode(&Value::Map(root)).unwrap())) else {
                unreachable!()
            };
            (records, root)
        };
        let proof = async || runtime.resolve(&gw, grant, "words", 100).await;
        let asked = || asks.load(Ordering::SeqCst);
        // The world is another build after the next connection: when its first proof is made, and what it was.
        let moved = async |to: Option<Older>, records: u64| {
            let (connection, _) = gw.link.asks_bodies();
            *older.lock().unwrap() = to.map(Arc::new);
            gone.notify_one();
            while gw.link.asks_bodies().0 == connection {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let (asks_before, read_before) = (asked(), read.load(Ordering::SeqCst));
            let first = proof().await;
            assert_eq!(asked(), asks_before + 1, "asked once at a connection");
            assert_eq!(read.load(Ordering::SeqCst) - read_before, records);
            first
        };
        assert!(
            matches!(moved(Some(whole(3)), 5).await, Owner::Proven(r, ..) if r.principal == me)
        );
        let before = asked();
        assert!(matches!(proof().await, Owner::Proven(..)));
        assert_eq!(asked(), before, "an older world is not asked again");
        assert!(matches!(
            moved(Some(whole(16_500)), 16_385).await,
            Owner::Refused
        ));
        assert!(
            matches!(moved(None, 0).await, Owner::Proven(..)),
            "a new world is asked anew"
        );
        gw.closing.send_replace(true);
        link.abort();
        world.abort();
        let _ = std::fs::remove_file(socket);
        let _ = std::fs::remove_dir_all(path);
    }
    /// #7147: one folder, two runtimes. The second is refused by name while the first holds it and waits; the first
    /// keeps writing words through its writer meanwhile; once it has gone, the second opens the folder and every word
    /// is kept.
    #[tokio::test]
    async fn a_second_runtime_is_refused_a_held_folder_then_opens_it_with_every_word_kept() {
        let (path, runtime, gw, grant, _token) = fixture("held-7147");
        let (inbox, profiles) = (path.join("inbox"), path.join("profiles"));
        let refused = Runtime::open(inbox.clone(), profiles.clone())
            .err()
            .expect("a second runtime is refused a held folder");
        assert!(held(&refused));
        assert_eq!(refused.to_string(), HELD);
        let said = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = {
            let said = said.clone();
            move |line: &str| said.lock().unwrap().push(line.to_owned())
        };
        let second =
            tokio::spawn(async move { Runtime::open_when_free(inbox, profiles, &log).await });
        let word = |n: u64| Item {
            id: format!("w{n}"),
            kind: Kind::Whisper,
            speaker: Id::new(Scope([6; 16]), 1).unwrap(),
            words: Some(format!("word {n}")),
            said_at: now(),
            invitation: None,
        };
        for n in 0..40 {
            let job = Job::Word(
                gw.clone(),
                grant,
                word(n),
                tokio::runtime::Handle::current(),
            );
            assert!(runtime.hand(&gw, job));
            if n % 8 == 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(
            !second.is_finished(),
            "the second waits while the first holds the folder"
        );
        assert_eq!(
            said.lock()
                .unwrap()
                .iter()
                .filter(|l| l.starts_with(HELD))
                .count(),
            1,
            "the refusal is said by name, once: {:?}",
            said.lock().unwrap()
        );
        // The first ends as a stopping gateway does: its writer finishes, then it is let go.
        runtime.settled();
        drop(runtime);
        let second = tokio::time::timeout(Duration::from_secs(5), second)
            .await
            .expect("the second opens once the first has gone")
            .unwrap()
            .unwrap();
        let (items, ..) = contents(&second.frame(&gw, grant).unwrap());
        let ids: BTreeSet<&str> = items
            .arr()
            .unwrap()
            .iter()
            .filter_map(|i| i.get("id").and_then(Json::str))
            .collect();
        for n in 0..40 {
            assert!(
                ids.contains(format!("w{n}").as_str()),
                "word w{n} is kept: {ids:?}"
            );
        }
        assert!(
            ids.contains("retained"),
            "the words kept before are kept: {ids:?}"
        );
        assert!(
            Runtime::open(path.join("inbox"), path.join("profiles")).is_err_and(|e| held(&e)),
            "the second now holds the folder"
        );
        second.settled();
        drop(second);
        std::fs::remove_dir_all(path).unwrap();
    }
    /// #7104: 70 words wait while their proofs go unanswered; the 6 past the bound are let go and recorded: as
    /// overflow in the Soul's kept inbox, on disk, and in the gauge.
    #[tokio::test]
    async fn words_let_go_past_the_waiting_bound_are_recorded_as_lost() {
        let (path, runtime, gw, grant, _token) = fixture("let-go-7104");
        let overflow = |frame: &str| match contents(frame).1.get("overflow") {
            Some(Json::Int(n)) => Some(*n),
            _ => None,
        };
        let before = overflow(&runtime.frame(&gw, grant).unwrap()).unwrap();
        let mut waiting: Vec<Vec<u8>> = (0..70u8).map(|n| vec![n]).collect();
        runtime.let_go(&gw, grant, &mut waiting);
        assert_eq!(waiting.len(), WAITING);
        assert_eq!(waiting[0], vec![6], "the oldest are let go");
        assert_eq!(
            overflow(&runtime.frame(&gw, grant).unwrap()),
            Some(before + 6),
            "the client reads the words let go as lost"
        );
        assert!(
            runtime.gauge().contains("6 let go unproven"),
            "{}",
            runtime.gauge()
        );
        let copy = runtime.settled_copy(&path.join("inbox"), &path.join("restarted"));
        let reopened = Runtime::open(copy, path.join("profiles")).unwrap();
        assert_eq!(
            overflow(&reopened.frame(&gw, grant).unwrap()),
            Some(before + 6),
            "the loss is on disk"
        );
        runtime.let_go(&gw, grant, &mut waiting);
        assert!(
            runtime.gauge().contains("6 let go unproven"),
            "within the bound, nothing more is let go"
        );
    }
    fn contents(frame: &str) -> (Json, Json, Json) {
        let value = json::parse(frame).unwrap();
        let inbox = value.get("inbox").unwrap();
        (
            inbox.get("items").unwrap().clone(),
            inbox.get("losses").unwrap().clone(),
            inbox.get("lossId").unwrap().clone(),
        )
    }
    #[tokio::test]
    async fn second_valid_token_preserves_recipient_replay_and_losses() {
        let (path, runtime, gw, grant, first) = fixture("rotation-regression");
        let before = runtime.frame(&gw, grant).unwrap();
        let second = Token::issue(grant).unwrap();
        gw.tokens.write().unwrap().add(grant, second.hash());
        runtime.register(&gw, grant, second.hash()).unwrap();
        let after = runtime.frame(&gw, grant).unwrap();
        let (items, losses, loss_id) = contents(&before);
        let (later_items, later_losses, later_id) = contents(&after);
        assert_eq!(
            later_items.arr().unwrap().len(),
            1,
            "second device must not discard retained words"
        );
        assert_eq!(
            later_items.arr().unwrap()[0].get("id"),
            items.arr().unwrap()[0].get("id")
        );
        assert_eq!((later_losses, later_id), (losses, loss_id));
        gw.tokens.write().unwrap().revoke(&second.hash());
        assert!(
            runtime.frame(&gw, grant).is_some(),
            "another valid token still authorizes the recipient"
        );
        let copy = runtime.settled_copy(&path.join("inbox"), &path.join("restarted"));
        let reopened = Runtime::open(copy, path.join("profiles")).unwrap();
        assert_eq!(
            contents(&reopened.frame(&gw, grant).unwrap())
                .0
                .arr()
                .unwrap()
                .len(),
            1
        );
        gw.tokens.write().unwrap().revoke(&first.hash());
        assert!(runtime.frame(&gw, grant).is_none());
        runtime.capture(&gw, grant).await;
        assert!(!runtime.store().entries().contains_key(&grant.to_text()));
        gw.closing.send_replace(true);
        tokio::task::yield_now().await;
        runtime.settled();
        std::fs::remove_dir_all(path).unwrap();
    }
    #[tokio::test]
    async fn unavailable_profiles_pause_without_deleting_and_retirement_revokes() {
        let (path, runtime, gw, grant, _) = fixture("profile-regression");
        let before = contents(&runtime.frame(&gw, grant).unwrap());
        for invalid in [
            vec![b'x'; 4 * 1024 * 1024 + 1],
            format!("words {} invalid-hex\n", grant.to_text()).into_bytes(),
            vec![0xff],
        ] {
            std::fs::write(&runtime.profiles, invalid).unwrap();
            assert!(runtime.frame(&gw, grant).is_none());
            runtime.ack(&gw, grant, r#"{"inboxAck":{"ids":["retained"]}}"#);
            let capture = runtime.capture(&gw, grant);
            assert!(
                tokio::time::timeout(Duration::from_millis(20), capture)
                    .await
                    .is_err(),
                "unavailable metadata must pause the worker, not revoke registration"
            );
            assert!(runtime.store().entries().contains_key(&grant.to_text()));
            std::fs::write(
                &runtime.profiles,
                format!("words {} 416461\n", grant.to_text()),
            )
            .unwrap();
            let restored = contents(&runtime.frame(&gw, grant).unwrap());
            assert_eq!(restored.0.arr().unwrap().len(), 1);
            assert_eq!(
                (restored.1, restored.2),
                (before.1.clone(), before.2.clone())
            );
        }
        std::fs::remove_file(&runtime.profiles).unwrap();
        assert!(
            runtime.frame(&gw, grant).is_none(),
            "missing export is unavailable, not proof of non-retirement"
        );
        std::fs::write(&runtime.profiles, format!("retired {}\n", grant.to_text())).unwrap();
        assert!(runtime.frame(&gw, grant).is_none());
        runtime.capture(&gw, grant).await;
        assert!(!runtime.store().entries().contains_key(&grant.to_text()));
        runtime.settled();
        std::fs::remove_dir_all(path).unwrap();
    }
    #[tokio::test]
    async fn c1_another_soul_and_a_creator_never_read_or_acknowledge_kept_words() {
        let (path, runtime, gw, grant, _) = fixture("privacy-regression");
        let before = contents(&runtime.frame(&gw, grant).unwrap());
        let other = Grant::Actor(Actor::Soul(Id::new(Scope([5; 16]), 2).unwrap()));
        let creator = Grant::Actor(Actor::Creator(Id::new(Scope([5; 16]), 3).unwrap()));
        let other_token = Token::issue(other).unwrap();
        let creator_token = Token::issue(creator).unwrap();
        gw.tokens.write().unwrap().add(other, other_token.hash());
        gw.tokens
            .write()
            .unwrap()
            .add(creator, creator_token.hash());
        // A creator sign-in never registers retention; the other Soul has its own, empty, inbox.
        runtime
            .register(&gw, creator, creator_token.hash())
            .unwrap();
        assert!(!runtime.store().entries().contains_key(&creator.to_text()));
        assert!(runtime.frame(&gw, creator).is_none());
        let profiles = std::fs::read_to_string(&runtime.profiles).unwrap();
        std::fs::write(
            &runtime.profiles,
            format!("{profiles}words {} 4f616b\n", other.to_text()),
        )
        .unwrap();
        runtime
            .store()
            .register(&other.to_text(), other_token.hash(), now())
            .unwrap();
        runtime
            .store()
            .put(
                &other.to_text(),
                Item {
                    id: "other".into(),
                    kind: Kind::Whisper,
                    speaker: Id::new(Scope([6; 16]), 1).unwrap(),
                    words: Some("words for the other Soul".into()),
                    said_at: now(),
                    invitation: None,
                },
                now(),
            )
            .unwrap();
        let theirs = runtime.frame(&gw, other).unwrap();
        assert!(!theirs.contains("kept words") && theirs.contains("words for the other Soul"));
        let mine = runtime.frame(&gw, grant).unwrap();
        assert!(!mine.contains("words for the other Soul"));
        // An ack is bound to the socket's own grant: another recipient's ids or loss do nothing.
        let forged = format!(
            r#"{{"inboxAck":{{"ids":["retained"],"lossId":{}}}}}"#,
            before.2.to_json()
        );
        for g in [other, creator] {
            runtime.ack(&gw, g, &forged);
        }
        let ids = |items: &Json| -> Vec<Json> {
            let items = items.arr().unwrap();
            items.iter().map(|i| i.get("id").unwrap().clone()).collect()
        };
        let after = contents(&runtime.frame(&gw, grant).unwrap());
        assert_eq!(ids(&after.0), ids(&before.0));
        assert_eq!((after.1, after.2), (before.1, before.2));
        let theirs = contents(&runtime.frame(&gw, other).unwrap());
        assert_eq!(ids(&theirs.0), vec![Json::s("other")]);
        runtime.settled();
        std::fs::remove_dir_all(path).unwrap();
    }
}
