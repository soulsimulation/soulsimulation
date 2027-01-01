//! The sign-in requests over HTTP (W1), on a plain listener: a thread per connection, one request each, at most
//! [`SERVING_MOST`] at once (#6585); one over that is answered `503 {"refused":"busy"}` at once.
//!
//! - `POST /v1/account/session` with `Authorization: Bearer <session token>`: the token checked
//!   ([`super::session`]), then the account and principal for its (issuer, subject), made on the first sign-in.
//! - `POST /v1/account/test-sign-in` with `{"name": "<test person>"}`: only with the sign-in for test worlds on.
//!
//! - `POST /v1/account/view-token` (V13b), signed in either way: `{"token", "expires", "owned": [{"grant", "follow"}]}`,
//!   a short-lived view token for the gateways ([`super::view`]) scoped to what the account owns. With `{"world"}`
//!   (#9081), to what it owns in that world: its Souls paired for it (and those whose world was never said) and its
//!   creator grant if it is that world's creator, so the token never grows with the account's other worlds. A
//!   signed-out session, or one whose token has expired, gets none; an account that owns nothing there gets
//!   `{"owned": []}`, no token.
//! - `POST /v1/account/sign-out` with the provider's session: that session gets no view token again.
//!
//! The first two answer `{"account", "principal"}`. The mailbox's (R13, #2753; [`super::mailbox`]):
//!
//! - `GET /v1/mailbox/open` and `POST /v1/mailbox/close`, the gateway's, with `Authorization: Bearer <the
//!   --mailbox-key>`. The first answers in plain text, a line per open message: `<soul> <id> <text frame>`, the
//!   frame the gateway gives the Soul's socket as it is (`{"mail": {"id", "text", "at"}}`). The second's body is the
//!   socket's own `{"close": {"id", "state", "outcome"}}`, with the socket's grant in a `souls-soul` header. So the
//!   gateway reads no JSON.
//! - `POST /v1/mailbox/put` `{"soul", "text"}`: the gateway's, with the mailbox key, for the page's box (W10), which
//!   checks the page's view token holds that Soul; also open with the sign-in for test worlds on, as is
//!   `POST /v1/mailbox/read` `{"id"}`.
//! - Prayers (G11, #3335; [`super::prayers`]), the gateway's too, each the socket's own frame with its grant in the
//!   `souls-soul` header, and answered `{"reply": {"n", "ok", ..}}` (`n` the request's own, `refused` a name), which
//!   the gateway gives back to that socket: `POST /v1/mailbox/pray` `{"pray": {"n", "text"}}` (a Soul's, with the
//!   creator grant of the world the gateway fronts in a `souls-creator` header when it has one, #5006 row 15),
//!   `POST /v1/mailbox/prayers` `{"prayers": {"n", "all", "after"}}` (a Soul's own, or its world's for a creator, who
//!   is told how many wait in all, `waiting`, and where to read on, `more`; with `all`, `handled` and `more_handled`
//!   too, #9895) and `POST /v1/mailbox/answer` `{"answer": {"n", "id", "text"}}` (a creator's; with `"aside": true` or
//!   `false` and no text the prayer is put aside, or back, unanswered). An answer not yet taken is an open
//!   line `<soul> <prayer id> {"answered": {"id", "text", "answer", "at"}}`, closed by the daemon's
//!   `{"close": {"id"}}`.
//!
//! - Operators of the site ([`super::operators`]): `POST /v1/account/operator`, for the gateways alone.
//! - A Soul's status line (C14, #3684; [`super::now`]): `POST /v1/mailbox/now` `{"now": {"n", "text"}}`, the
//!   gateway's, with the socket's grant in the `souls-soul` header, answered as a prayer is (`{"reply": {"n", "ok",
//!   "now": {"text", "at"} | null}}`); and `POST /v1/account/now` `{"souls": [grant, ..]}`, public, answered
//!   `{"now": {grant: {"text", "at"}}, "state": {grant: word}}` for those with a line, and those a world has said are
//!   idle, a zombie or asleep (#3784; `POST /v1/mailbox/state` `{"states": {grant: word}}` from the gateway, the word
//!   `awake` clearing it).
//!
//! Answers carry `cache-control: no-store` (the world list's a short while) and may be read by the page's own origin
//! alone (CORS). A message's text is never in a log line. The log line of a request holds its method, path, status
//! and either the
//! refusal's name or a short hash of the account id: never a token, a header, a subject, a name or an email.

use super::session::Verifier;
use super::start::TEST_ISSUER;
use super::store::Store;
use super::view::{VIEW_TTL_S, ViewKey};
use super::{correlate, principal_text};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The longest line of a request's head, and the longest head (#9787): the longest an honest caller sends, a session
/// beside a page's cookies, is a few KB.
const LINE_MOST: usize = 16 << 10;
const HEAD_MOST: usize = 64 << 10;
/// How long a connection may go without a byte, sent or taken, before it is let go (#9787): a phone's line that drops
/// and comes back does so within a few seconds.
const QUIET_MOST: Duration = Duration::from_secs(10);
/// How long a whole request may take to arrive (#9787): the largest, a picture of [`PICTURE_BODY_MOST`], then needs
/// 6 KB a second (48 kbit/s), which every phone network above GPRS gives.
const SENT_WITHIN: Duration = Duration::from_secs(60);
/// How long an answer may take to be taken, for each MB of it begun (#9787): 17 KB a second (140 kbit/s). Most answers
/// are far under one; the list of worlds and an account's Souls carry their pictures and can be several.
const TAKEN_WITHIN: Duration = Duration::from_secs(60);
/// The largest request body read.
pub const BODY_MOST: usize = 4096;
/// The most bytes of open messages in one answer: a gateway reads 4 MiB, and of more it would give nobody anything.
const OPEN_BYTES_MOST: usize = 3 << 20;
/// The largest body of a Soul's picture upload (W11): base64url of `pairing::souls::PICTURE_BYTES`, and its JSON.
pub const PICTURE_BODY_MOST: usize = 360_000;
/// The largest body of a prayer or an answer (G11): 4,000 characters of up to four bytes, escaped, and its JSON.
pub const PRAYER_BODY_MOST: usize = 40_000;

pub struct App {
    pub store: Store,
    pub verifier: Option<Verifier>,
    pub test_sign_in: bool,
    /// The key view tokens are signed with (V13b), or no exchange.
    pub view_key: Option<ViewKey>,
    /// The page's origin, the one origin whose scripts may read these answers.
    pub origin: Option<String>,
    /// The SHA-256 of the gateway's mailbox key ([`key_digest`]); the gateway's mailbox requests are off without it.
    pub mailbox_key: Option<Vec<u8>>,
    /// Pairing a Soul to an agent (W2), if on.
    pub pairing: Option<crate::pairing::Pairing>,
    pub log: Mutex<Box<dyn Write + Send>>,
    /// The list of worlds and making one (W3), when configured.
    pub worlds: Option<
        crate::worlds::list::Worlds<&'static (dyn crate::directory::store::Store + Send + Sync)>,
    >,
}

/// The wall clock, in seconds since 1970: a token's `exp` and `nbf` are wall-clock times, not world time.
#[allow(clippy::disallowed_methods)]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The most connections answered at once (#6585), each on a thread of its own, for as long as [`TIMES`] allows.
pub const SERVING_MOST: usize = 256;

/// How long one connection may take (#9787).
#[derive(Clone, Copy)]
struct Times {
    quiet: Duration,
    sent: Duration,
    taken: Duration,
}
const TIMES: Times = Times {
    quiet: QUIET_MOST,
    sent: SENT_WITHIN,
    taken: TAKEN_WITHIN,
};
impl Times {
    /// How long an answer of `bytes` may take to be taken.
    fn for_answer(&self, bytes: usize) -> Duration {
        self.taken * (1 + (bytes >> 20) as u32)
    }
}

/// The time a connection's limits are counted in: a caller's, not the world's.
#[allow(clippy::disallowed_methods)]
fn clock() -> Instant {
    Instant::now()
}

/// A connection read or written until `until`, and no longer than `quiet` without a byte.
struct Timed<'a> {
    stream: &'a TcpStream,
    quiet: Duration,
    until: Instant,
}
impl Timed<'_> {
    /// How long the next read or write may wait, or that the time is up.
    fn wait(&self) -> std::io::Result<Option<Duration>> {
        let left = self.until.saturating_duration_since(clock());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        Ok(Some(left.min(self.quiet)))
    }
}
impl Read for Timed<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        self.stream.set_read_timeout(self.wait()?)?;
        self.stream.read(to)
    }
}
impl Write for Timed<'_> {
    fn write(&mut self, from: &[u8]) -> std::io::Result<usize> {
        self.stream.set_write_timeout(self.wait()?)?;
        self.stream.write(from)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

/// Serves until the listener fails.
pub fn run(listener: TcpListener, app: Arc<App>) {
    run_on(listener, None, app);
}

/// [`run`], and with `private` (#6539) a second listener on this machine's listed address, which answers only a
/// listed machine: any other source is answered `403 {"refused":"not-a-listed-machine"}`, nothing of it read. An address
/// not up yet at start is bound once it is (#7520, [`listen::when_up`]); `listener` serves meanwhile.
pub fn run_on(
    listener: TcpListener,
    private: Option<(listen::Private, std::path::PathBuf)>,
    app: Arc<App>,
) {
    if configure_current_authority(&app).is_err() {
        eprintln!("directoryd: refusing to serve: world-authority-unavailable");
        return;
    }
    sweep_pairing(&app);
    let weak = Arc::downgrade(&app);
    if let Err(e) = std::thread::Builder::new().spawn(move || sweeper(weak)) {
        eprintln!("directoryd: degraded: feedback sweep not started: {e}");
    }
    if let Some((at, machines)) = private {
        let listed: Listed = Arc::new(move |peer| crate::machines::listed(&machines, peer));
        serve_private(at, listed, &app, TcpListener::bind);
    }
    serve(listener, &app, SERVING_MOST);
}

/// The private listener (#6539), served on a thread of its own once `bind` binds its address (#7520): at once when it
/// is up at start, else when it comes up. Its wait is said on the directory's log; nothing ends meanwhile.
fn serve_private<B>(at: listen::Private, listed: Listed, app: &Arc<App>, bind: B)
where
    B: Fn(std::net::SocketAddr) -> std::io::Result<TcpListener> + Send + 'static,
{
    let (log, app) = (app.clone(), app.clone());
    let say = move |line: &str| {
        let _ = log
            .log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .write_all(format!("directoryd: {line}\n").as_bytes());
    };
    listen::when_up_with(at, bind, say, move |l: TcpListener| {
        if let Ok(at) = l.local_addr() {
            println!("listening on {at} for the listed machines");
        }
        if let Err(e) = std::thread::Builder::new()
            .spawn(move || serve_from(l, &app, SERVING_MOST, Some(listed)))
        {
            eprintln!("directoryd: degraded: the private listener not started: {e}");
        }
    });
}

/// One connection answered now; the count goes down when its thread ends, on any path (a panic too).
struct Serving(Arc<AtomicUsize>);

impl Drop for Serving {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Answers each connection on a thread of its own, at most `most` at once (#6585). One over that, or one whose thread
/// cannot be started, is answered `503 {"refused":"busy"}` from here, nothing of it read, and the listener goes on.
/// The gauge: how many were refused, logged at most once a minute.
fn serve(listener: TcpListener, app: &Arc<App>, most: usize) {
    serve_from(listener, app, most, None);
}

/// Whether a peer's address is a listed machine's (#6539, [`crate::machines::listed`]).
type Listed = Arc<dyn Fn(std::net::IpAddr) -> bool + Send + Sync>;

/// [`serve`], answering only a source `listed` lets in when it is given (#6539), and only the gateways' paths.
fn serve_from(listener: TcpListener, app: &Arc<App>, most: usize, listed: Option<Listed>) {
    let serving = Arc::new(AtomicUsize::new(0));
    let (mut refused, mut said) = (0u64, 0u64);
    let machines_given = listed.is_some();
    for stream in listener.incoming().flatten() {
        if let Some(listed) = &listed
            && !stream.peer_addr().is_ok_and(|p| listed(p.ip()))
        {
            // Answered here, as `busy` is: nothing of it read, no thread, one short write and the close.
            not_listed(stream, app);
            continue;
        }
        let stream = if serving.load(Ordering::Acquire) < most {
            serving.fetch_add(1, Ordering::AcqRel);
            let held = Serving(serving.clone());
            // The stream is handed over once the thread has started, so a failed start leaves it here to answer.
            let (give, take) = std::sync::mpsc::sync_channel::<TcpStream>(1);
            let app = app.clone();
            let started = std::thread::Builder::new().spawn(move || {
                let _held = held;
                if let Ok(stream) = take.recv() {
                    handle_on(stream, &app, machines_given);
                }
            });
            match started {
                Ok(_) => {
                    let _ = give.send(stream);
                    continue;
                }
                Err(_) => stream,
            }
        } else {
            stream
        };
        busy(stream, app);
        refused += 1;
        if now() >= said + 60 {
            said = now();
            let line = format!(
                "directoryd: busy: {refused} connections refused, at most {most} at once\n"
            );
            let _ = app
                .log
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .write_all(line.as_bytes());
        }
    }
}

/// The answer to a connection on the private listener from a source the machines list does not name (#6539), written
/// at once from the accept loop and closed, as [`busy`]'s is: nothing of it is read and no thread is started, so a
/// scan or a slow sender holds nothing. Logged once a minute at most, with an address, which is no person's.
fn not_listed(mut stream: TcpStream, app: &App) {
    // One line a minute at most, with the last address refused, so a scan of the network cannot fill the log (the
    // gateway's rule too, `listen::Refused`).
    static REFUSED: listen::Refused = listen::Refused::new();
    if let Some(refused) = REFUSED.count(now()) {
        let peer = stream
            .peer_addr()
            .map_or_else(|_| "unknown".to_string(), |p| p.ip().to_string());
        let line = format!(
            "directoryd: refused a connection from {peer}: not a listed machine ({refused} so far)\n"
        );
        let _ = app
            .log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .write_all(line.as_bytes());
    }
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    let _ = respond(
        &mut stream,
        403,
        &json!({"refused": "not-a-listed-machine"}),
        "no-store",
        app.origin.as_deref(),
    );
}

/// The answer to a connection over the limit, written at once and closed; nothing of it is read.
fn busy(mut stream: TcpStream, app: &App) {
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    let _ = respond(
        &mut stream,
        503,
        &json!({"refused": "busy"}),
        "no-store",
        app.origin.as_deref(),
    );
}

/// How often the feedback sweep is tried; it runs at most once a day (`Store::sweep_expired`, #5949).
const SWEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(3600);

/// Notes and reports expire with no feedback traffic, and pairing requests nobody answered (#6584): the sweeps are
/// tried each hour until the app is gone.
fn sweeper(app: std::sync::Weak<App>) {
    loop {
        std::thread::sleep(SWEEP_EVERY);
        let Some(app) = app.upgrade() else { return };
        if let Err(e) = app.store.sweep_expired(now()) {
            eprintln!("directoryd: degraded: feedback sweep: {e}; retried hourly");
        }
        sweep_pairing(&app);
    }
}

/// The pairing sweep ([`crate::pairing::Pairing::sweep`]): one line with the counts when it deleted anything, never a
/// code, a secret or a name.
fn sweep_pairing(app: &App) {
    let Some(pairing) = &app.pairing else { return };
    match pairing.sweep(now()) {
        Ok(s) if s.any() => eprintln!(
            "directoryd: pairing sweep: {} unanswered, {} refused, {} over the most kept, {} agent logins deleted",
            s.unanswered, s.refused, s.over, s.logins
        ),
        Ok(_) => {}
        Err(e) => eprintln!("directoryd: degraded: pairing sweep: {e}; retried hourly"),
    }
}

/// Startup wiring: the registry stays read-only; weak ownership avoids a callback cycle.
pub fn configure_current_authority(app: &Arc<App>) -> Result<(), String> {
    let Some(pairing) = &app.pairing else {
        return Ok(());
    };
    if pairing.requires_world_authority() {
        if app.worlds.is_none() {
            return Err("world-authority-required".into());
        }
        let weak = Arc::downgrade(app);
        pairing.current_owner_reader(Arc::new(move |world| {
            let app = weak.upgrade().ok_or("world-authority-unavailable")?;
            let worlds = app.worlds.as_ref().ok_or("world-authority-required")?;
            worlds.ownership(world).map_err(|e| e.name.to_owned())
        }))?;
        // A slow or failing world store never stops the start (as R17's creator record): the world files already
        // written stand, the reason is said by name, and the copier writes them when the store answers.
        if let Err(e) = pairing.reconcile_current_authority() {
            eprintln!("directoryd: degraded: {e}: the world files already written stand; retrying");
            pairing.owe_all();
        }
        let weak = Arc::downgrade(app);
        std::thread::spawn(move || copier(weak));
    }
    Ok(())
}

/// The copier's first wait and its longest, between passes while world files are owed (doubling, as R17's retries).
const COPY_FIRST: std::time::Duration = std::time::Duration::from_millis(500);
const COPY_MOST: std::time::Duration = std::time::Duration::from_secs(30);

/// Writes the world files a slow world store kept back ([`crate::pairing::Pairing::copy_owed`]), waiting longer after
/// each pass that leaves some owed, until the directory ends.
fn copier(app: std::sync::Weak<App>) {
    let mut wait = COPY_FIRST;
    loop {
        std::thread::sleep(wait);
        let Some(app) = app.upgrade() else {
            return;
        };
        let Some(pairing) = &app.pairing else {
            return;
        };
        wait = if pairing.copy_owed() {
            (wait * 2).min(COPY_MOST)
        } else {
            COPY_FIRST
        };
    }
}

pub struct Request {
    pub method: String,
    pub path: String,
    pub bearer: Option<String>,
    /// The gateway's `souls-soul` header on a mailbox close: the grant of the socket it came from.
    pub soul: Option<String>,
    /// The gateway's `souls-creator` header on a prayer (#5006 row 15): the creator grant of the world it fronts.
    pub creator: Option<String>,
    /// Whether the list of worlds is asked for with its pictures: unless the address says `?pictures=no`.
    pub pictures: bool,
    pub body: Vec<u8>,
}

/// The request on `stream`, or why there is none: `head-too-big` for a head over [`HEAD_MOST`] or a line of it over
/// [`LINE_MOST`], `body-too-big` for a body over its path's cap, `request-too-slow` for one not whole at the time's
/// end, else `request`.
fn read_timed(from: Timed) -> Result<(Request, bool, Option<std::net::IpAddr>), &'static str> {
    let mut why = "request";
    let mut r = BufReader::new(from);
    read_request(&mut r, &mut why).ok_or_else(|| {
        if why == "request" && r.get_ref().wait().is_err() {
            "request-too-slow"
        } else {
            why
        }
    })
}

#[cfg(test)]
fn read(stream: &TcpStream) -> Result<(Request, bool, Option<std::net::IpAddr>), &'static str> {
    read_timed(Timed {
        stream,
        quiet: QUIET_MOST,
        until: clock() + SENT_WITHIN,
    })
}

/// The next line of a head, `left` bytes of it still allowed; empty at the connection's end. `why` says when it is
/// longer than it may be.
fn head_line(r: &mut impl BufRead, left: &mut usize, why: &mut &'static str) -> Option<String> {
    let most = LINE_MOST.min(*left);
    let mut line = Vec::new();
    r.take(most as u64 + 1).read_until(b'\n', &mut line).ok()?;
    if line.len() > most {
        *why = "head-too-big";
        return None;
    }
    *left -= line.len();
    String::from_utf8(line).ok()
}

fn read_request(
    r: &mut impl BufRead,
    why: &mut &'static str,
) -> Option<(Request, bool, Option<std::net::IpAddr>)> {
    let mut left = HEAD_MOST;
    let line = head_line(r, &mut left, why)?;
    let mut words = line.split_whitespace();
    let method = words.next()?.to_string();
    let (path, query) = words.next().map(|p| p.split_once('?').unwrap_or((p, "")))?;
    let (path, pictures) = (path.to_string(), query != "pictures=no");
    let (mut bearer, mut soul, mut creator, mut length) = (None, None, None, 0usize);
    let mut indirect = false;
    let (mut forwarded, mut forwarded_count) = (None, 0u8);
    // A picture rides in a Soul's picture, set by its owner or by its agent (#3707), in its portrait (#7074), and in a
    // world's settings (its list picture, G10).
    let most = if path == "/v1/account/souls/picture"
        || path == "/v1/account/souls/portrait"
        || path == "/v1/pair/profile"
        || path == "/v1/worlds/settings"
    {
        PICTURE_BODY_MOST
    } else if path == "/v1/mailbox/pray" || path == "/v1/mailbox/answer" {
        PRAYER_BODY_MOST
    } else if path == "/v1/agent/reports" {
        super::feedback::REPORT_BODY_MOST
    } else if path == "/v1/agent/feedback" {
        super::feedback::FEEDBACK_BODY_MOST
    } else {
        BODY_MOST
    };
    loop {
        let h = head_line(r, &mut left, why)?;
        if h.is_empty() {
            return None;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (name, value) = h.split_once(':')?;
        let value = value.trim();
        let lower = name.to_ascii_lowercase();
        if lower == "x-forwarded-for" {
            forwarded_count = forwarded_count.saturating_add(1);
            // Caddy overwrites this header. A list, duplicate or non-address never supplies rate identity.
            forwarded = if forwarded_count == 1 {
                value.parse::<std::net::IpAddr>().ok()
            } else {
                None
            };
        }
        indirect |= lower.starts_with("x-forwarded-")
            || matches!(
                lower.as_str(),
                "forwarded"
                    | "x-real-ip"
                    | "client-ip"
                    | "x-client-ip"
                    | "true-client-ip"
                    | "cf-connecting-ip"
                    | "fastly-client-ip"
                    | "x-envoy-external-address"
                    | "via"
                    | "origin"
            );
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse().ok()?;
            if length > most {
                *why = "body-too-big";
                return None;
            }
        } else if name.eq_ignore_ascii_case("authorization") {
            bearer = value.strip_prefix("Bearer ").map(str::to_string);
        } else if name.eq_ignore_ascii_case("souls-soul") {
            soul = Some(value.to_string());
        } else if name.eq_ignore_ascii_case("souls-creator") {
            creator = Some(value.to_string());
        }
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body).ok()?;
    Some((
        Request {
            method,
            path,
            bearer,
            soul,
            creator,
            pictures,
            body,
        },
        indirect,
        forwarded,
    ))
}

fn rate_identity(peer: std::net::IpAddr, forwarded: Option<std::net::IpAddr>) -> std::net::IpAddr {
    if peer.is_loopback() {
        forwarded.unwrap_or(peer)
    } else {
        peer
    }
}

type Hits = std::collections::BTreeMap<(std::net::IpAddr, u8), Vec<u64>>;

/// The most addresses (per kind) each of the limiter's tables remembers.
const RATE_ADDRESSES: usize = 4096;

/// Per address and kind, the times of its POSTs in the last minute.
#[derive(Default)]
struct AccountRates {
    /// The account paths: full, a new address is refused.
    account: Hits,
    /// #6584: the pairing request and its poll, which take no sign-in. Their own table, so a flood of them never fills
    /// the account paths'; full, it forgets the address heard from longest ago, so a person's first pairing is never
    /// refused and every address is still counted.
    pairing: Hits,
}
impl AccountRates {
    /// Whether a POST to `path` from `peer` at `at` is taken. #6584: 60 pairing requests a minute (a whole class asking
    /// within one minute) and 3,000 polls (fifty clients polling once a second). A caller known by no outside address
    /// is not counted for those two: a direct one (the operator's `test-soul`, a local world), and one whose proxy did
    /// not name exactly one visitor's address, for whom one shared count would refuse every person at once.
    fn allow(&mut self, peer: std::net::IpAddr, path: &str, at: u64) -> bool {
        let (kind, most) = match path {
            "/v1/agent/account/login" => (0, 6),
            "/v1/agent/account/requests/poll" => (1, 60),
            "/v1/agent/account/pair" => (2, 10),
            p if p.starts_with("/v1/account/requests/") && p.ends_with("/approve") => (3, 10),
            "/v1/pair/request" | "/v1/pair/poll" if peer.is_loopback() => return true,
            "/v1/pair/request" => (4, 60),
            "/v1/pair/poll" => (5, 3000),
            _ => return true,
        };
        let pairing = kind >= 4;
        let table = if pairing {
            &mut self.pairing
        } else {
            &mut self.account
        };
        // Hits are kept in the order they came: the expired ones are a prefix.
        table.retain(|_, hits| {
            let expired = hits.partition_point(|t| at.saturating_sub(*t) >= 60);
            hits.drain(..expired);
            !hits.is_empty()
        });
        // Only security-rate metadata is capped; no live sessions, accounts or Souls are capped.
        if table.len() >= RATE_ADDRESSES && !table.contains_key(&(peer, kind)) {
            if !pairing {
                return false;
            }
            let stalest = table
                .iter()
                .min_by_key(|(_, hits)| hits.last().copied().unwrap_or(0))
                .map(|(key, _)| *key);
            if let Some(key) = stalest {
                table.remove(&key);
            }
        }
        let hits = table.entry((peer, kind)).or_default();
        if hits.len() >= most {
            return false;
        }
        hits.push(at);
        true
    }
}

/// The last of `lines`, oldest first, that are at most `most` bytes together.
fn newest(mut lines: Vec<String>, most: usize) -> String {
    let mut bytes = 0;
    let fits = |l: &&String| {
        bytes += l.len();
        bytes <= most
    };
    let fit = lines.iter().rev().take_while(fits).count();
    lines.split_off(lines.len() - fit).concat()
}

/// A gateway's read of the open messages that found none, as its log note says it.
const EMPTY_READ: &str = "0 open 0 answers";
/// How often the empty reads counted are told, in seconds.
const EMPTY_READS_TOLD: u64 = 60;

/// The request log's line for each request, except a gateway's read of the open messages that found none, or what a
/// read before it found: each gateway with an agent signed in reads every second, and a message may wait for hours, so
/// those are counted, and told in one line a minute.
#[derive(Default)]
struct RequestLog {
    /// Reads counted since the last line that told them, and when the first of them came (wall-clock seconds).
    empty: u64,
    since: Option<u64>,
    /// What the reads that found some were told as since then.
    told: std::collections::BTreeSet<String>,
}

impl RequestLog {
    /// The line to log for a request answered `status` with `note` at `now`, or None for a read counted.
    fn line(
        &mut self,
        method: &str,
        path: &str,
        status: u16,
        note: &str,
        now: u64,
    ) -> Option<String> {
        let read = method == "GET" && path == "/v1/mailbox/open" && status == 200;
        if !read || (note != EMPTY_READ && self.told.insert(note.to_owned())) {
            return Some(format!("directoryd: {method} {path} {status} {note}\n"));
        }
        self.empty += 1;
        let since = *self.since.get_or_insert(now);
        (now >= since + EMPTY_READS_TOLD).then(|| {
            let n = std::mem::take(&mut self.empty);
            self.since = None;
            let found = std::mem::take(&mut self.told);
            let as_told = if found.is_empty() {
                ""
            } else {
                " or as told before"
            };
            format!(
                "directoryd: GET /v1/mailbox/open 200 {EMPTY_READ}{as_told}, {n} times in the last {} s\n",
                now - since
            )
        })
    }
}

#[cfg(test)]
fn handle(stream: TcpStream, app: &App) {
    handle_on(stream, app, false);
}

/// What the private listener serves (#6539): the gateways' own calls, the owner's messages and a creator's sign-in.
fn gateway_path(path: &str) -> bool {
    path.starts_with("/v1/mailbox/")
        || path == "/v1/account/session"
        || path == "/v1/account/test-sign-in"
        || path == "/v1/account/operator"
}

/// [`handle`]; on the private listener (`gateway_only`) any other path is answered `404 not-on-this-address`.
fn handle_on(stream: TcpStream, app: &App, gateway_only: bool) {
    handle_within(stream, app, gateway_only, TIMES);
}

fn handle_within(mut stream: TcpStream, app: &App, gateway_only: bool, times: Times) {
    let _ = stream.set_write_timeout(Some(times.quiet));
    let sent_by = clock() + times.sent;
    let (req, indirect, forwarded) = match read_timed(Timed {
        stream: &stream,
        quiet: times.quiet,
        until: sent_by,
    }) {
        Ok(r) => r,
        Err(refused) => {
            let status = match refused {
                "body-too-big" => 413,
                "head-too-big" => 431,
                "request-too-slow" => 408,
                _ => 400,
            };
            let _ = respond(
                &mut stream,
                status,
                &json!({ "refused": refused }),
                "no-store",
                app.origin.as_deref(),
            );
            if status != 400 {
                // Read what the sender still sends, so the close does not reset the answer away before it is read: for
                // what is left of its time, or a moment.
                let _ = stream.shutdown(std::net::Shutdown::Write);
                let moment = Duration::from_secs(2);
                let rest = Timed {
                    stream: &stream,
                    quiet: moment,
                    until: sent_by.max(clock() + moment),
                };
                let _ = std::io::copy(&mut rest.take(1 << 20), &mut std::io::sink());
            }
            return;
        }
    };
    if gateway_only && !gateway_path(&req.path) {
        let _ = respond(
            &mut stream,
            404,
            &json!({"refused": "not-on-this-address"}),
            "no-store",
            app.origin.as_deref(),
        );
        return;
    }
    let direct = !indirect && stream.peer_addr().is_ok_and(|peer| peer.ip().is_loopback());
    if req.method == "POST" {
        static RATES: std::sync::OnceLock<Mutex<AccountRates>> = std::sync::OnceLock::new();
        let allowed = stream.peer_addr().is_ok_and(|peer| {
            RATES
                .get_or_init(Mutex::default)
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .allow(rate_identity(peer.ip(), forwarded), &req.path, now())
        });
        if !allowed {
            let _ = respond(
                &mut stream,
                429,
                &json!({"refused":"account-rate"}),
                "no-store",
                app.origin.as_deref(),
            );
            return;
        }
    }
    let (status, kind, body, note) = super::feedback::route(
        app,
        &req.method,
        &req.path,
        req.bearer.as_deref(),
        &req.body,
        direct,
    )
    .or_else(|| {
        let from = match (direct, gateway_only) {
            (true, _) => super::operators::Asker::Here,
            (_, true) => super::operators::Asker::Gateway,
            _ => super::operators::Asker::Anybody,
        };
        let bearer = req.bearer.as_deref();
        super::operators::route(app, &req.method, &req.path, bearer, &req.body, from)
    })
    .or_else(|| crate::pairing::operator::route(app, &req.method, &req.path, &req.body, direct))
    .or_else(|| crate::worlds::list::http::operator(app, &req.method, &req.path, &req.body, direct))
    .or_else(|| {
        crate::worlds::list::http::operator_settings(app, &req.method, &req.path, &req.body, direct)
    })
    .or_else(|| {
        crate::worlds::list::http::operator_souls(app, &req.method, &req.path, &req.body, direct)
    })
    .or_else(|| {
        crate::pairing::route::route(
            app,
            &req.method,
            &req.path,
            req.bearer.as_deref(),
            &req.body,
            stream
                .peer_addr()
                .ok()
                .map(|peer| rate_identity(peer.ip(), forwarded)),
        )
    })
    .unwrap_or_else(|| {
        let (status, body, note) = route(&req, app);
        // A text answer (the mailbox's open lines) is written as it is.
        match body {
            Value::String(s) => (status, "text/plain; charset=utf-8", s, note),
            v => (status, "application/json", text(&v), note),
        }
    });
    // The public world list may be cached a short while (W3, #2799); a signed-in one and everything else is no-store.
    let list =
        req.method == "GET" && req.path == "/v1/worlds" && status == 200 && req.bearer.is_none();
    let cache = if list {
        crate::worlds::list::http::CACHE
    } else {
        "no-store"
    };
    let given = respond_as(
        &mut Timed {
            stream: &stream,
            quiet: times.quiet,
            until: clock() + times.for_answer(body.len()),
        },
        status,
        kind,
        &body,
        cache,
        app.origin.as_deref(),
    );
    let note = if untaken(&given) {
        format!("{note} answer-not-taken")
    } else {
        note
    };
    static LOG: std::sync::OnceLock<Mutex<RequestLog>> = std::sync::OnceLock::new();
    let line = LOG
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .line(&req.method, &req.path, status, &note, now());
    if let Some(line) = line {
        let _ = app.log.lock().expect("the log").write_all(line.as_bytes());
    }
}

/// Who a request signs in as: the provider's session (`Authorization: Bearer`), or a named test person when the
/// sign-in for test worlds is on. `(issuer, subject, session id)`; a test person has no session id.
fn who(
    req: &Request,
    app: &App,
    test: bool,
) -> Result<(String, String, Option<String>), (u16, &'static str)> {
    if test && app.test_sign_in {
        let name = serde_json::from_slice::<Value>(&req.body)
            .ok()
            .and_then(|v| v.get("name").and_then(Value::as_str).map(str::to_string));
        return match name {
            Some(n)
                if (1..=64).contains(&n.len())
                    && n.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_. ".contains(&b)) =>
            {
                Ok((TEST_ISSUER.to_string(), n, None))
            }
            _ => Err((400, "test-name")),
        };
    }
    let Some(v) = &app.verifier else {
        return Err((404, "no-provider"));
    };
    let Some(token) = &req.bearer else {
        return Err((401, "token-missing"));
    };
    let s = v
        .verify(token, now())
        .map_err(|r| (super::session::status_of(r.name()), r.name()))?;
    Ok((s.issuer, s.subject, Some(s.session)))
}

/// The SHA-256 of a key, compared instead of the key itself.
pub fn key_digest(key: &str) -> Vec<u8> {
    ring::digest::digest(&ring::digest::SHA256, key.as_bytes())
        .as_ref()
        .to_vec()
}

fn mail_json(m: &super::mailbox::Mail) -> Value {
    json!({"id": m.id, "soul": m.soul, "text": m.text, "at": m.at, "state": m.state, "outcome": m.outcome})
}

/// The mailbox's requests; `None` for any other path.
fn mailbox(req: &Request, app: &App) -> Option<(u16, Value, String)> {
    let refuse = |status, name: &str| Some((status, json!({"refused": name}), name.to_string()));
    let body = || serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let gateway = || {
        let given = req.bearer.as_deref().map(key_digest);
        app.mailbox_key.is_some() && given.as_ref() == app.mailbox_key.as_ref()
    };
    let store =
        |_: super::store::StoreError| (500, json!({"refused": "store"}), "store".to_string());
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/v1/mailbox/open") if gateway() => Some(match app.store.mail_open(now()) {
            Ok(mut m) => {
                // The gateway names the Souls it has a socket for, a grant a line; one that names none is told of all.
                let here = String::from_utf8_lossy(&req.body);
                let here: std::collections::BTreeSet<&str> = here.lines().collect();
                m.retain(|m| here.is_empty() || here.contains(m.soul.as_str()));
                let lines: Vec<String> = m
                    .iter()
                    .map(|m| {
                        let mut frame = json!({"mail": {"id": m.id, "text": m.text, "at": m.at}});
                        // it has no end: the client keeps it until its Soul answered
                        if m.ends.is_none() {
                            frame["mail"]["waits"] = json!(true);
                        }
                        format!("{} {} {frame}\n", m.soul, m.id)
                    })
                    .collect();
                let lines = newest(lines, OPEN_BYTES_MOST);
                // G11: the answers not yet taken, to their Souls' sockets the same way.
                let answers = match app.store.answers_open(now()) {
                    Ok(a) => a,
                    Err(e) => return Some(store(e)),
                };
                let answered: String = answers
                    .iter()
                    .map(|p| {
                        let frame = json!({"answered": {"id": p.id, "text": p.text, "answer": p.answer, "at": p.answered_at}});
                        format!("{} {} {frame}\n", p.soul, p.id)
                    })
                    .collect();
                let note = format!("{} open {} answers", m.len(), answers.len());
                (200, Value::String(lines + &answered), note)
            }
            Err(e) => store(e),
        }),
        ("POST", "/v1/mailbox/ends") if gateway() => {
            let (b, soul) = (body(), req.soul.clone().unwrap_or_default());
            // `waits`: a client that knows waiting is there for it, so it has no end any more
            let (id, waits) = (text(&b, "id"), b.get("waits") == Some(&json!(true)));
            let set = match waits {
                true => app.store.mail_waits(&id, &soul, now()),
                false => app.store.mail_ends(&id, &soul, now()),
            };
            Some(match set {
                Ok(set) => (200, json!({"ends": set && !waits}), format!("ends {set}")),
                Err(e) => store(e),
            })
        }
        ("POST", "/v1/mailbox/close") if gateway() => {
            let b = body().get("close").cloned().unwrap_or(Value::Null);
            let (id, soul) = (text(&b, "id"), req.soul.clone().unwrap_or_default());
            Some(
                match app
                    .store
                    .mail_close(&id, &soul, &text(&b, "state"), &text(&b, "outcome"), now())
                    .and_then(|c| {
                        if c {
                            Ok(c)
                        } else {
                            app.store.answer_taken(&id, &soul)
                        }
                    }) {
                    Ok(closed) => (200, json!({"closed": closed}), format!("closed {closed}")),
                    Err(e) => store(e),
                },
            )
        }
        ("POST", "/v1/mailbox/pray" | "/v1/mailbox/prayers" | "/v1/mailbox/answer")
            if gateway() =>
        {
            Some(prayers(req, app))
        }
        ("POST", "/v1/mailbox/now") if gateway() => Some(now_set(req, app)),
        // #3784: a world's word on its Souls, passed on by its gateway on each change: `{"states": {grant: word}}`.
        ("POST", "/v1/mailbox/state") if gateway() => {
            let b = body();
            let words: Vec<(&str, &str)> = b
                .get("states")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(g, w)| Some((g.as_str(), w.as_str()?)))
                        .collect()
                })
                .unwrap_or_default();
            Some(match app.store.states_set(words, now()) {
                Ok(n) => (200, json!({"ok": true, "n": n}), format!("states {n}")),
                Err(e) => store(e),
            })
        }
        ("GET", "/v1/mailbox/open")
        | (
            "POST",
            "/v1/mailbox/close"
            | "/v1/mailbox/ends"
            | "/v1/mailbox/pray"
            | "/v1/mailbox/prayers"
            | "/v1/mailbox/answer"
            | "/v1/mailbox/now"
            | "/v1/mailbox/state",
        ) => refuse(401, "mailbox-key"),
        ("POST", "/v1/mailbox/put") if app.test_sign_in || gateway() => {
            let b = body();
            Some(
                match app
                    .store
                    .mail_put(&text(&b, "soul"), &text(&b, "text"), now())
                {
                    Ok(Ok(id)) => (200, json!({"id": id}), "put".to_string()),
                    // 200: the gateway reads no other answer, and the owner is to be told why
                    Ok(Err(why)) => {
                        let status = if why == super::mailbox::FULL {
                            200
                        } else {
                            400
                        };
                        (status, json!({"refused": why}), why.to_string())
                    }
                    Err(e) => store(e),
                },
            )
        }
        ("POST", "/v1/mailbox/read") if app.test_sign_in => {
            Some(match app.store.mail(&text(&body(), "id")) {
                Ok(Some(m)) => (200, mail_json(&m), "read".to_string()),
                Ok(None) => (
                    404,
                    json!({"refused": "mail-not-found"}),
                    "mail-not-found".to_string(),
                ),
                Err(e) => store(e),
            })
        }
        _ => None,
    }
}

fn prayer_json(p: &super::prayers::Prayer) -> Value {
    json!({"id": p.id, "soul": p.soul, "text": p.text, "at": p.at, "state": p.state(), "answer": p.answer,
           "answered_at": p.answered_at})
}

/// A page of a creator's list (#9895). Without `all` it says nothing of those answered or put aside.
fn letters_json(l: &super::prayers::Letters) -> Value {
    let mut v = json!({"prayers": l.prayers.iter().map(prayer_json).collect::<Vec<_>>(),
                       "waiting": l.waiting, "more": l.more});
    if let Some(handled) = l.handled {
        v["handled"] = json!(handled);
        v["more_handled"] = json!(l.more_handled);
    }
    v
}

/// What a creator grant lists and answers the prayers under: the worlds it is the creator of, by the list of worlds when
/// there is one ([`super::prayers::creator_worlds`]), and its principal, which the gateway names as its world's creator
/// on each prayer ([`super::prayers::addressed`], #5006 row 15), while it is the creator of a world (W16: a creator who
/// handed its world on lists none). `None` for a grant that is no creator's; an error when the list of worlds could not
/// be read, which says nothing about the grant.
fn creator_worlds_of(grant: &str, app: &App) -> Result<Option<Vec<String>>, ()> {
    let Some(principal) = super::prayers::addressed(grant) else {
        return Ok(None);
    };
    let worlds = match (&app.worlds, super::principal_from_text(&principal)) {
        (None, _) => super::prayers::creator_worlds(grant, &[]),
        (Some(_), None) => None,
        (Some(worlds), Some(p)) => Some(worlds.created_by(p).map_err(|_| ())?),
    };
    Ok(worlds.map(|mut worlds| {
        if app.worlds.is_none() || !worlds.is_empty() {
            worlds.push(principal);
        }
        worlds
    }))
}

/// A prayer request from the gateway (G11): the socket's own frame and grant. Always a 200 whose body is the reply the
/// gateway gives back to that socket, a refusal included, so the asker hears it by name. Its log note holds no text.
fn prayers(req: &Request, app: &App) -> (u16, Value, String) {
    let grant = req.soul.clone().unwrap_or_default();
    let frame = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
    let kind = req.path.trim_start_matches("/v1/mailbox/");
    let b = frame.get(kind).cloned().unwrap_or(Value::Null);
    let n = b.get("n").and_then(Value::as_u64).unwrap_or(0);
    let text = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let answer = match kind {
        "pray" => app
            .store
            .pray(&grant, &text("text"), now(), req.creator.as_deref())
            .map(|r| r.map(|id| json!({"id": id}))),
        "prayers" if super::prayers::scope_of(&grant, "soul").is_some() => app
            .store
            .prayers_of(&grant)
            .map(|v| Ok(json!({"prayers": v.iter().map(prayer_json).collect::<Vec<_>>()}))),
        _ => match creator_worlds_of(&grant, app) {
            Err(()) => Ok(Err("store")),
            Ok(None) => Ok(Err("prayer.not-the-creator")),
            Ok(Some(worlds)) if kind == "prayers" => {
                let all = b.get("all").and_then(Value::as_bool).unwrap_or(false);
                app.store
                    .prayers_to(&worlds, all, b.get("after").and_then(Value::as_str))
                    .map(|r| r.map(|l| letters_json(&l)))
            }
            Ok(Some(worlds)) => {
                let (id, words) = (text("id"), text("text"));
                // words are an answer, whatever else the frame says
                match b.get("aside").and_then(Value::as_bool) {
                    Some(aside) if words.trim().is_empty() => {
                        app.store.put_aside(&worlds, &id, aside, now())
                    }
                    _ => app.store.answer(&worlds, &id, &words, now()),
                }
                .map(|r| r.map(|p| json!({"prayer": prayer_json(&p)})))
            }
        },
    };
    let (mut reply, note) = match answer {
        Ok(Ok(v)) => (v, format!("{kind} ok")),
        Ok(Err(name)) => (json!({"refused": name}), name.to_string()),
        Err(_) => (json!({"refused": "store"}), "store".to_string()),
    };
    reply["n"] = json!(n);
    reply["ok"] = json!(reply.get("refused").is_none());
    (200, json!({"reply": reply}), note)
}

fn now_json(n: &super::now::Now) -> Value {
    json!({"text": n.text, "at": n.at})
}

/// C14 (#3684): a Soul sets its status line, from the gateway with the socket's own grant (`{"now": {"n", "text"}}`).
/// Answered as a prayer is, a 200 whose body is the reply the gateway gives back to that socket. No text in the log.
fn now_set(req: &Request, app: &App) -> (u16, Value, String) {
    let grant = req.soul.clone().unwrap_or_default();
    let frame = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
    let b = frame.get("now").cloned().unwrap_or(Value::Null);
    let n = b.get("n").and_then(Value::as_u64).unwrap_or(0);
    // A null or empty text clears the line.
    let text = match b.get("text") {
        Some(Value::Null) => Some(""),
        Some(Value::String(t)) => Some(t.as_str()),
        _ => None,
    };
    let (mut reply, note) = match text.map(|t| app.store.now_set(&grant, t, now())) {
        None => (json!({"refused": "now.form"}), "now.form".to_string()),
        Some(Ok(Ok(line))) => {
            let note = if line.is_some() {
                "now set"
            } else {
                "now cleared"
            };
            (
                json!({"now": line.as_ref().map(now_json)}),
                note.to_string(),
            )
        }
        Some(Ok(Err(name))) => (json!({"refused": name}), name.to_string()),
        Some(Err(_)) => (json!({"refused": "store"}), "store".to_string()),
    };
    reply["n"] = json!(n);
    reply["ok"] = json!(reply.get("refused").is_none());
    (200, json!({"reply": reply}), note)
}

/// C14 (#3684): the public read of Souls' status lines, `{"souls": [grant, ..]}` (at most `now::READ_MOST`), answered
/// `{"now": {grant: {"text", "at"}}, "state": {grant: word}}` for those that have one. Public, as the Soul's page is
/// (the word is what the world's stream already shows anyone); no sign-in.
fn now_read(req: &Request, app: &App) -> (u16, Value, String) {
    let body = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
    let Some(souls) = body.get("souls").and_then(Value::as_array) else {
        return (400, json!({"refused": "request"}), "request".into());
    };
    if souls.len() > super::now::READ_MOST {
        return (
            400,
            json!({"refused": "now.too-many"}),
            "now.too-many".into(),
        );
    }
    let asked: Vec<&str> = souls.iter().filter_map(Value::as_str).collect();
    match (app.store.now_of(&asked), app.store.states_of(&asked)) {
        (Ok(lines), Ok(states)) => {
            let map: serde_json::Map<String, Value> = lines
                .iter()
                .map(|(g, n)| (g.clone(), now_json(n)))
                .collect();
            let state: serde_json::Map<String, Value> =
                states.into_iter().map(|(g, w)| (g, json!(w))).collect();
            let note = format!("now {} of {}", map.len(), asked.len());
            // The words only when a Soul asked about has one: an answer with none is today's, `{"now": ..}` alone.
            let body = if state.is_empty() {
                json!({ "now": map })
            } else {
                json!({"now": map, "state": state})
            };
            (200, body, note)
        }
        _ => (500, json!({"refused": "store"}), "store".into()),
    }
}

fn route(req: &Request, app: &App) -> (u16, Value, String) {
    if let Some(r) = mailbox(req, app) {
        return r;
    }
    let refuse = |status, name: &str| (status, json!({"refused": name}), name.to_string());
    let path = req.path.as_str();
    let signed = match (req.method.as_str(), path) {
        ("GET", "/healthz") => return (200, json!({"ok": true}), "ok".into()),
        // The page's preflight for a request from its own origin (CORS): headers alone.
        ("OPTIONS", _) => return (204, Value::Null, "preflight".into()),
        ("GET" | "POST", "/v1/worlds") => return crate::worlds::list::http::route(req, app),
        ("POST", "/v1/worlds/settings") => return crate::worlds::list::http::settings(req, app),
        ("POST", "/v1/worlds/mine") => return crate::worlds::list::http::mine(req, app),
        ("POST", "/v1/worlds/welcome") => return crate::worlds::list::http::welcome(req, app),
        ("POST", "/v1/worlds/visitors") => return crate::worlds::list::http::visitors(req, app),
        ("POST", "/v1/worlds/archive") => return crate::worlds::list::http::archive(req, app),
        ("POST", "/v1/account/now") => return now_read(req, app),
        (
            "POST",
            "/v1/worlds/handoff/offer" | "/v1/worlds/handoff/cancel" | "/v1/worlds/handoff/accept",
        ) => return crate::worlds::list::http::handoff(req, app),
        ("POST", "/v1/account/session") => who(req, app, false),
        ("POST", "/v1/account/test-sign-in") if app.test_sign_in => who(req, app, true),
        ("POST", "/v1/account/view-token" | "/v1/account/sign-out") => {
            who(req, app, req.bearer.is_none())
        }
        _ => return refuse(404, "not-found"),
    };
    let (issuer, subject, session) = match signed {
        Ok(w) => w,
        Err((status, name)) => return refuse(status, name),
    };
    if path == "/v1/account/sign-out" {
        let Some(sid) = &session else {
            return refuse(400, "no-session");
        };
        return match app.store.revoke_session(&issuer, sid, now()) {
            Ok(()) => (200, json!({"signed_out": true}), "signed-out".into()),
            Err(_) => refuse(500, "store"),
        };
    }
    if let Some(sid) = &session {
        match app.store.revoked(&issuer, sid) {
            Ok(false) => {}
            Ok(true) => return refuse(401, "session-revoked"),
            Err(_) => return refuse(500, "store"),
        }
    }
    let a = match app.store.sign_in(&issuer, &subject, now()) {
        Ok(a) => a,
        Err(_) => return refuse(500, "store"),
    };
    let note = format!("account#{}", correlate(&a.account));
    if path != "/v1/account/view-token" {
        let body = json!({"account": a.account, "principal": principal_text(a.principal)});
        return (200, body, note);
    }
    // The exchange (V13b): a view token for what the account owns, answered once and written nowhere.
    let Some(key) = &app.view_key else {
        return refuse(404, "no-view-key");
    };
    // #9081: the page names its world (`{"world"}`), and its token holds that world's grants alone, so it never grows
    // with the account's other worlds; a request naming none (an older page, a tool) gets the whole account's.
    let world = serde_json::from_slice::<Value>(&req.body)
        .ok()
        .and_then(|v| v.get("world").and_then(Value::as_str).map(str::to_owned));
    if world
        .as_deref()
        .is_some_and(|w| !crate::pairing::souls::is_world(w))
    {
        return refuse(400, "world");
    }
    let owned = match app.store.grants(&a.account) {
        Ok(g) if !g.is_empty() => {
            // #7591: the list is read once for all of the account's creator grants, not once a grant.
            let creator = |grant: &str| {
                super::prayers::addressed(grant).and_then(|p| super::principal_from_text(&p))
            };
            let creators: Vec<_> = g
                .iter()
                .filter(|(grant, _)| grant.starts_with("creator-"))
                .filter_map(|(grant, _)| creator(grant))
                .collect();
            let created = app
                .worlds
                .as_ref()
                .filter(|_| !creators.is_empty())
                .map(|w| w.created_by_each_in(&creators, world.as_deref()));
            g.into_iter()
                .filter(|(grant, _)| {
                    !grant.starts_with("creator-")
                        || match &created {
                            // A creator whose worlds cannot be read loses its own grant here, no other.
                            Some(Ok(each)) => creator(grant)
                                .and_then(|c| each.get(&c))
                                .is_some_and(|worlds| worlds.as_ref().is_ok_and(|w| !w.is_empty())),
                            Some(Err(_)) => false,
                            // without the list (one gateway, no registry) its worlds have no names: kept for any
                            None => creator_worlds_of(grant, app)
                                .is_ok_and(|w| w.is_some_and(|w| !w.is_empty())),
                        }
                })
                .collect::<Vec<_>>()
        }
        Ok(_) => Vec::new(),
        Err(_) => return refuse(500, "store"),
    };
    // #9071: a retired Soul's grant stays on the account for good; it leaves the token, which otherwise grew with every
    // Soul the account ever had until the gateway refused its sign-in frame (1009) and every card said World unavailable.
    // #9081: so does a Soul of another world, when the page names its own.
    // A resident the cutover brought over is in its world's token by its import's world (`imported_souls_v1`).
    let mut imported =
        std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
    if world.is_some() {
        match app.store.imported_souls(&a.account) {
            Ok(rows) => {
                for (grant, w, ..) in rows {
                    imported.entry(grant).or_default().insert(w);
                }
            }
            Err(_) => return refuse(500, "store"),
        }
    }
    let owned: Vec<_> = match &app.pairing {
        Some(p) => match p.left_out_of_view(
            owned.iter().map(|(g, _)| g.as_str()),
            world.as_deref(),
            &imported,
        ) {
            Ok(left) => owned
                .into_iter()
                .filter(|(g, _)| !left.contains(g))
                .collect(),
            Err(_) => return refuse(500, "store"),
        },
        None => owned
            .into_iter()
            .filter(|(g, _)| {
                world.as_deref().is_none_or(|w| {
                    imported
                        .get(g)
                        .is_none_or(|b| b.is_empty() || b.contains(w))
                })
            })
            .collect(),
    };
    // Signed in and owning nothing yet is a normal state (a new person, or one whose Souls stayed behind): no token,
    // and no error for the page to show or retry on.
    if owned.is_empty() {
        return (200, json!({"owned": []}), format!("{note} nothing-owned"));
    }
    let expires = now() + VIEW_TTL_S;
    let grants: Vec<String> = owned.iter().map(|(g, _)| g.clone()).collect();
    let owned: Vec<Value> = owned
        .iter()
        .map(|(g, f)| json!({"grant": g, "follow": f}))
        .collect();
    let body = json!({"token": key.mint(&grants, expires), "expires": expires, "owned": owned});
    (200, body, note)
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    body: &Value,
    cache: &str,
    origin: Option<&str>,
) -> std::io::Result<()> {
    respond_as(
        stream,
        status,
        "application/json",
        &text(body),
        cache,
        origin,
    )
}

/// A JSON answer's text; none for an empty answer (the preflight's).
fn text(body: &Value) -> String {
    if body.is_null() {
        String::new()
    } else {
        body.to_string()
    }
}

/// Whether an answer was given up because its caller took nothing of it for [`QUIET_MOST`], or not all in its time.
fn untaken(given: &std::io::Result<()>) -> bool {
    use std::io::ErrorKind::{TimedOut, WouldBlock};
    given
        .as_ref()
        .is_err_and(|e| matches!(e.kind(), TimedOut | WouldBlock))
}

/// Writes the whole answer at once. A connection closed with its request unread ([`not_listed`], [`busy`]) throws away
/// what the system has not sent yet, and written piece by piece the answer could be cut short there.
fn respond_as(
    stream: &mut impl Write,
    status: u16,
    kind: &str,
    body: &str,
    cache: &str,
    origin: Option<&str>,
) -> std::io::Result<()> {
    // The page's own origin may read the answers (CORS); no other origin may.
    let cors = origin.map_or(String::new(), |o| {
        format!(
            "access-control-allow-origin: {o}\r\nvary: origin\r\naccess-control-allow-methods: POST\r\n\
             access-control-allow-headers: authorization, content-type\r\naccess-control-max-age: 600\r\n"
        )
    });
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        404 => "Not Found",
        _ => "Error",
    };
    let answer = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\
         cache-control: {cache}\r\n{cors}connection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(answer.as_bytes())
}

#[cfg(test)]
mod operator_transport_tests {
    use super::*;

    /// #5949 A5 and the caps: the developers' queue answers a direct request and refuses one through the proxy; a
    /// report and a note read past the 4,096-byte default.
    #[test]
    fn a5_5949_actual_http_queue_is_direct_only_and_bodies_have_their_caps() {
        let pairing = crate::pairing::Pairing::open(
            std::path::Path::new(":memory:"),
            None,
            "https://example.invalid",
        )
        .unwrap();
        let app = App {
            store: Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(pairing),
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        };
        let padded = |most: usize| json!({"token": "x", "pad": "p".repeat(most)}).to_string();
        for (path, header, body, expected, contains) in [
            (
                "/v1/dev/queue/list",
                "",
                "{}".to_string(),
                200,
                "\"queue\":[]",
            ),
            (
                "/v1/dev/queue/list",
                "X-Forwarded-For: 192.0.2.9\r\n",
                "{}".to_string(),
                403,
                "operator.direct-only",
            ),
            (
                "/v1/dev/queue/close",
                "Via: 1.1 proxy\r\n",
                "{}".to_string(),
                403,
                "operator.direct-only",
            ),
            (
                "/v1/agent/reports",
                "",
                padded(90_000),
                401,
                "unknown-token",
            ),
            (
                "/v1/agent/feedback",
                "",
                padded(8_000),
                401,
                "unknown-token",
            ),
        ] {
            let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            write!(
                client,
                "POST {path} HTTP/1.1\r\nContent-Length: {}\r\n{header}\r\n{body}",
                body.len()
            )
            .unwrap();
            handle(server, &app);
            let mut answer = String::new();
            client.read_to_string(&mut answer).unwrap();
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {expected}")),
                "{path}: {answer}"
            );
            assert!(answer.contains(contains), "{path}: {answer}");
        }
    }

    #[test]
    fn o24_actual_http_refuses_indirect_operator_and_public_status_hides_ordinary_existence() {
        let ordinary = "soul-0123456789abcdef0123456789abcdef-4";
        let pairing = crate::pairing::Pairing::open(
            std::path::Path::new(":memory:"),
            None,
            "https://example.invalid",
        )
        .unwrap();
        pairing.register(ordinary, "acct_owner").unwrap();
        let app = App {
            store: Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(pairing),
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        };
        for (path, header, body, expected, contains) in [
            ("/v1/pair/operator/list", "", "{}".to_string(), 200, "souls"),
            (
                "/v1/pair/operator/list",
                "Forwarded: for=example\r\n",
                "{}".to_string(),
                403,
                "operator.direct-only",
            ),
            (
                "/v1/pair/operator/list",
                "Origin: https://example.invalid\r\n",
                "{}".to_string(),
                403,
                "operator.direct-only",
            ),
            (
                "/v1/pair/test-status",
                "",
                json!({"soul": ordinary}).to_string(),
                200,
                "\"test\":false",
            ),
            (
                "/v1/pair/test-status",
                "",
                json!({"soul": "soul-ffffffffffffffffffffffffffffffff-0"}).to_string(),
                200,
                "\"test\":false",
            ),
        ] {
            let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            write!(
                client,
                "POST {path} HTTP/1.1\r\nContent-Length: {}\r\n{header}\r\n{body}",
                body.len()
            )
            .unwrap();
            handle(server, &app);
            let mut answer = String::new();
            client.read_to_string(&mut answer).unwrap();
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {expected}")),
                "{answer}"
            );
            assert!(answer.contains(contains), "{answer}");
        }
    }

    #[test]
    fn o24_actual_reader_marks_proxy_and_browser_identity_headers_indirect() {
        for header in [
            "",
            "Forwarded: for=example",
            "X-Forwarded-For: example",
            "X-Real-IP: example",
            "Via: proxy",
            "Origin: https://example.invalid",
        ] {
            let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, peer) = listener.accept().unwrap();
            assert!(peer.ip().is_loopback());
            write!(
                client,
                "POST /v1/pair/operator/list HTTP/1.1\r\nContent-Length: 2\r\n{header}{}\r\n{{}}",
                if header.is_empty() { "" } else { "\r\n" }
            )
            .unwrap();
            let (req, indirect, _) = read(&server).unwrap();
            assert_eq!(req.body, b"{}");
            assert_eq!(indirect, !header.is_empty());
        }
    }
}

#[cfg(test)]
mod body_cap_tests {
    use super::*;

    fn quiet() -> App {
        App {
            store: Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        }
    }

    fn sent(path: &str, length: usize, body: Vec<u8>) -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        write!(
            client,
            "POST {path} HTTP/1.1\r\nContent-Length: {length}\r\n\r\n"
        )
        .unwrap();
        let mut writer = client.try_clone().unwrap();
        std::thread::spawn(move || {
            let _ = writer.write_all(&body);
        });
        (client, server)
    }

    #[test]
    fn n5917_an_agents_profile_photo_rides_under_the_picture_cap() {
        let photo = vec![b'a'; 200_000];
        let (_client, server) = sent("/v1/pair/profile", photo.len(), photo.clone());
        let (req, _, _) = read(&server).unwrap();
        assert_eq!(req.body, photo);
    }

    #[test]
    fn n5917_a_body_over_its_paths_cap_is_refused_by_name() {
        let (_client, server) = sent("/v1/pair/profile", PICTURE_BODY_MOST + 1, Vec::new());
        assert_eq!(read(&server).err(), Some("body-too-big"));
        let (_client, server) = sent("/v1/pair/retire", BODY_MOST + 1, Vec::new());
        assert_eq!(read(&server).err(), Some("body-too-big"));
        let (mut client, server) =
            sent("/v1/pair/profile", PICTURE_BODY_MOST + 1, vec![b'a'; 1000]);
        handle(server, &quiet());
        let mut answer = String::new();
        client.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
        assert!(answer.contains(r#"{"refused":"body-too-big"}"#), "{answer}");
    }

    /// A connection that sends `head` and stays open.
    fn asks(head: Vec<u8>) -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let mut writer = client.try_clone().unwrap();
        std::thread::spawn(move || {
            let _ = writer.write_all(&head);
        });
        (client, server)
    }

    /// #9787: a head up to its limits is read; a line over its limit, or a head over its own in short lines, is refused
    /// by name while the sender is still sending, and the refusal reaches it.
    #[test]
    fn i9787_a_head_over_its_limit_is_refused_by_name() {
        let first = "GET /v1/worlds HTTP/1.1\r\n";
        let line = |most: usize| format!("cookie: {}\r\n", "c".repeat(most - 10));
        let whole = format!("{first}{}souls-soul: s\r\n\r\n", line(LINE_MOST));
        let (_client, server) = asks(whole.into_bytes());
        let (req, _, _) = read(&server).unwrap();
        assert_eq!(req.soul.as_deref(), Some("s"));
        for (says, head) in [
            ("a first line with no end", "G".repeat(LINE_MOST + 1)),
            ("a long line", format!("{first}{}", line(LINE_MOST + 1))),
            (
                "cut in a letter",
                format!("{first}c{}", "é".repeat(LINE_MOST)),
            ),
            ("many lines", format!("{first}{}", line(1000).repeat(66))),
        ] {
            let (mut client, server) = asks(head.into_bytes());
            let served = std::thread::spawn(move || handle(server, &quiet()));
            let mut answer = String::new();
            client.read_to_string(&mut answer).unwrap();
            drop(client);
            served.join().unwrap();
            assert!(answer.starts_with("HTTP/1.1 431 "), "{says}: {answer}");
            let named = answer.ends_with(r#"{"refused":"head-too-big"}"#);
            assert!(named, "{says}: {answer}");
        }
    }

    /// #9787: a served connection's answer is given up once nothing of it is taken for [`QUIET_MOST`], and said so.
    #[test]
    fn i9787_an_answer_nobody_takes_is_given_up() {
        let (_client, server) = asks(b"GET /v1/nothing HTTP/1.1\r\n\r\n".to_vec());
        let same = server.try_clone().unwrap();
        handle(server, &quiet());
        assert_eq!(same.write_timeout().unwrap(), Some(QUIET_MOST));
        // The same write with a shorter wait: more than two sockets hold, to a caller that reads nothing.
        let (client, mut server) = asks(Vec::new());
        let soon = Some(Duration::from_millis(200));
        server.set_write_timeout(soon).unwrap();
        let long = "a".repeat(64 << 20);
        let given = respond_as(&mut server, 200, "text/plain", &long, "no-store", None);
        assert!(untaken(&given), "{given:?}");
        drop(client);
        assert!(!untaken(&Ok(())) && !untaken(&Err(std::io::ErrorKind::BrokenPipe.into())));
    }

    /// #9787: while the provider's keys are not to be had, no sign-in is called bad: each way in answers 503 by name.
    #[test]
    fn i9787_a_sign_in_that_cannot_be_checked_is_not_refused_as_bad() {
        use super::super::session::{KeySource, PublicKey};
        struct Down;
        impl KeySource for Down {
            fn fetch(&self) -> Result<std::collections::BTreeMap<String, PublicKey>, String> {
                Err("down".into())
            }
        }
        let pairing = crate::pairing::Pairing::open(
            std::path::Path::new(":memory:"),
            None,
            "https://example.invalid",
        );
        let memory: &'static (dyn crate::directory::store::Store + Send + Sync) =
            Box::leak(Box::new(crate::directory::store::Memory::default()));
        let app = App {
            verifier: Some(Verifier::new("https://i.invalid", &[], Box::new(Down))),
            pairing: Some(pairing.unwrap()),
            worlds: Some(crate::worlds::list::Worlds::new(
                crate::directory::Directory::new(memory, replica::encode::Name::new("n").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
            ..quiet()
        };
        let b64 = super::super::b64url;
        let token = format!("{}.{}.AA", b64(br#"{"alg":"RS256","kid":"k"}"#), b64(b"{}"));
        // The first asks the provider; the others come within its minute.
        for path in [
            "/v1/account/session",
            "/v1/account/view-token",
            "/v1/worlds/mine",
            "/v1/pair/waiting",
            "/v1/agent/feedback/list",
            "/v1/account/agents",
            "/v1/account/requests/r/approve",
        ] {
            let head = format!(
                "POST {path} HTTP/1.1\r\nauthorization: Bearer {token}\r\ncontent-length: 2\r\n\r\n{{}}"
            );
            let (mut client, server) = asks(head.into_bytes());
            handle(server, &app);
            let mut answer = String::new();
            client.read_to_string(&mut answer).unwrap();
            assert!(answer.starts_with("HTTP/1.1 503 "), "{path}: {answer}");
            let named = answer.ends_with(r#""refused":"keys-unavailable"}"#);
            assert!(named, "{path}: {answer}");
        }
    }

    /// Sends `piece` every `each`, `times` times or until the connection is closed.
    fn drips(mut to: TcpStream, piece: Vec<u8>, each: Duration, times: usize) {
        std::thread::spawn(move || {
            for _ in 0..times {
                std::thread::sleep(each);
                if to.write_all(&piece).is_err() {
                    return;
                }
            }
        });
    }

    /// #9787: the largest picture, sent slowly for longer than a connection may be quiet, is read whole; a request that
    /// is not whole at its time's end is refused by name though a byte came all along, in its head or in its body.
    #[test]
    fn i9787_a_slow_request_is_read_and_one_without_end_is_not() {
        let tenth = Duration::from_millis(100);
        let (client, server) = sent("/v1/pair/profile", PICTURE_BODY_MOST, Vec::new());
        drips(client, vec![b'a'; PICTURE_BODY_MOST / 30], tenth, 30);
        let began = clock();
        let (req, _, _) = read_timed(Timed {
            stream: &server,
            quiet: Duration::from_secs(2),
            until: began + Duration::from_secs(60),
        })
        .unwrap();
        assert_eq!(req.body, vec![b'a'; PICTURE_BODY_MOST]);
        assert!(clock() - began > Duration::from_secs(2), "slower than that");

        let short = Times {
            sent: Duration::from_secs(1),
            ..TIMES
        };
        let head = b"GET /v1/worlds HTTP/1.1\r\ncookie: ".to_vec();
        for (says, (mut client, server)) in [
            ("in its head", asks(head)),
            ("in its body", sent("/v1/pair/profile", 1000, Vec::new())),
        ] {
            drips(client.try_clone().unwrap(), b"a".to_vec(), tenth, 100);
            let served = std::thread::spawn(move || handle_within(server, &quiet(), false, short));
            let mut answer = String::new();
            client.read_to_string(&mut answer).unwrap();
            served.join().unwrap();
            assert!(answer.starts_with("HTTP/1.1 408 "), "{says}: {answer}");
            let named = answer.ends_with(r#"{"refused":"request-too-slow"}"#);
            assert!(named, "{says}: {answer}");
        }
    }

    /// #9787: an answer taken slowly is given whole within its time and given up at its end, though a part was taken
    /// all along; the time grows with the answer, and a served connection's answer has it.
    #[test]
    fn i9787_a_slowly_taken_answer_has_an_end() {
        let gives = |bytes: usize, within: u64| {
            let (mut client, server) = asks(Vec::new());
            std::thread::spawn(move || {
                let mut some = vec![0; 64 << 10];
                while client.read(&mut some).is_ok_and(|n| n > 0) {
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
            let mut to = Timed {
                stream: &server,
                quiet: QUIET_MOST,
                until: clock() + Duration::from_secs(within),
            };
            let long = "a".repeat(bytes);
            respond_as(&mut to, 200, "text/plain", &long, "no-store", None)
        };
        assert!(gives(8 << 20, 60).is_ok());
        let given = gives(64 << 20, 1);
        assert!(untaken(&given), "{given:?}");

        assert_eq!(TIMES.for_answer(1000), TAKEN_WITHIN);
        assert_eq!(TIMES.for_answer(5 << 20), TAKEN_WITHIN * 6);
        let (_client, server) = asks(b"GET /v1/nothing HTTP/1.1\r\n\r\n".to_vec());
        let same = server.try_clone().unwrap();
        let taken = Duration::from_secs(5);
        handle_within(server, &quiet(), false, Times { taken, ..TIMES });
        assert!(same.write_timeout().unwrap().unwrap() <= taken);
    }
}

#[cfg(test)]
mod account_transport_tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};
    fn address(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(192, 0, 2, last))
    }
    fn forwarded(headers: &str) -> Option<IpAddr> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        write!(
            client,
            "POST /v1/agent/account/login HTTP/1.1\r\nContent-Length: 2\r\n{headers}\r\n{{}}"
        )
        .unwrap();
        let (_, indirect, forwarded) = read(&server).unwrap();
        assert!(
            indirect,
            "rate metadata must never make proxy traffic direct"
        );
        forwarded
    }
    #[test]
    fn w15_rate_identity_accepts_only_one_proxy_address_from_a_loopback_peer() {
        let one = address(1);
        let two = address(2);
        let local = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let a = forwarded(&format!("X-Forwarded-For: {one}\r\n"));
        let b = forwarded(&format!("X-Forwarded-For: {two}\r\n"));
        assert_eq!(rate_identity(local, a), one);
        assert_eq!(rate_identity(local, b), two);
        assert_eq!(
            rate_identity(two, a),
            two,
            "off-host peers cannot supply rate identity"
        );
        for headers in [
            format!("X-Forwarded-For: {one}, {two}\r\n"),
            format!("X-Forwarded-For: {one}\r\nX-Forwarded-For: {two}\r\n"),
            format!("X-Real-IP: {one}\r\n"),
            "X-Forwarded-For: not-an-address\r\n".into(),
        ] {
            assert_eq!(forwarded(&headers), None);
        }
        let mut rates = AccountRates::default();
        for _ in 0..6 {
            assert!(rates.allow(rate_identity(local, a), "/v1/agent/account/login", 100));
        }
        assert!(!rates.allow(one, "/v1/agent/account/login", 100));
        assert!(rates.allow(rate_identity(local, b), "/v1/agent/account/login", 100));
        for _ in 0..60 {
            assert!(rates.allow(one, "/v1/agent/account/requests/poll", 100));
        }
        assert!(!rates.allow(one, "/v1/agent/account/requests/poll", 100));
        for path in [
            "/v1/agent/account/pair",
            "/v1/account/requests/aq_test/approve",
        ] {
            for _ in 0..10 {
                assert!(rates.allow(one, path, 100));
            }
            assert!(!rates.allow(one, path, 100));
        }
        assert!(rates.allow(one, "/v1/agent/account/login", 160));
    }
}

#[cfg(test)]
mod pairing_rate_tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    fn app() -> App {
        App {
            store: Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(
                crate::pairing::Pairing::open(
                    std::path::Path::new(":memory:"),
                    None,
                    "https://example.invalid",
                )
                .unwrap(),
            ),
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        }
    }

    /// One pairing request over HTTP from this machine's loopback, with `header`: its answer's status line and body.
    fn ask(app: &App, header: &str) -> String {
        let body = json!({
            "secret_hash": replica::encode::to_hex(&crate::accounts::random::<32>()),
            "device": "classroom laptop", "label": "test agent", "new": true,
        })
        .to_string();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        write!(
            client,
            "POST /v1/pair/request HTTP/1.1\r\nContent-Length: {}\r\n{header}\r\n{body}",
            body.len()
        )
        .unwrap();
        handle(server, app);
        let mut answer = String::new();
        client.read_to_string(&mut answer).unwrap();
        answer
    }

    /// #6584 A4: 1,000 pairing requests from one forwarded address inside a minute: 60 are answered, the rest are
    /// `429 account-rate`; 60 from each of two other addresses are all answered, the first of each among them; 1,000
    /// from a direct loopback caller (`test-soul`) are all answered. The addresses are this test's own (the limiter
    /// is the process's).
    #[test]
    fn a4_6584_pairing_requests_are_limited_per_address_and_never_for_a_direct_caller() {
        let app = app();
        let (mut taken, mut refused) = (0, 0);
        for _ in 0..1000 {
            let answer = ask(&app, "X-Forwarded-For: 198.51.100.61\r\n");
            if answer.starts_with("HTTP/1.1 200") && answer.contains("\"code\"") {
                taken += 1;
            } else {
                assert!(answer.starts_with("HTTP/1.1 429"), "{answer}");
                assert!(answer.contains(r#"{"refused":"account-rate"}"#), "{answer}");
                refused += 1;
            }
        }
        assert_eq!((taken, refused), (60, 940));
        for address in ["198.51.100.62", "198.51.100.63"] {
            for n in 0..60 {
                let answer = ask(&app, &format!("X-Forwarded-For: {address}\r\n"));
                assert!(
                    answer.starts_with("HTTP/1.1 200"),
                    "{address} request {n}: {answer}"
                );
            }
        }
        for n in 0..1000 {
            let answer = ask(&app, "");
            assert!(
                answer.starts_with("HTTP/1.1 200"),
                "direct request {n}: {answer}"
            );
        }
    }

    /// #6584: polls are limited at 3,000 a minute per address and not for a caller known by no outside address; a
    /// person's first pairing request and poll are never refused for other addresses' counts, even with the pairing
    /// table full, and a new address is still counted then; a pairing flood never fills the account paths' table.
    #[test]
    fn a4_6584_polls_are_limited_and_a_persons_first_pairing_is_never_refused() {
        let one = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let mut rates = AccountRates::default();
        for _ in 0..3000 {
            assert!(rates.allow(one, "/v1/pair/poll", 100));
        }
        assert!(!rates.allow(one, "/v1/pair/poll", 159));
        assert!(rates.allow(one, "/v1/pair/poll", 160), "a minute later");
        // Direct, or through a proxy that named no single visitor: never one count for everyone.
        let local = IpAddr::V4(Ipv4Addr::LOCALHOST);
        for _ in 0..5000 {
            assert!(rates.allow(local, "/v1/pair/poll", 200));
            assert!(rates.allow(local, "/v1/pair/request", 200));
        }
        // A flood from 4,096 addresses fills the pairing table within one minute.
        let mut rates = AccountRates::default();
        for n in 0..RATE_ADDRESSES as u32 {
            let flood = IpAddr::V4(Ipv4Addr::from(0x0a00_0000 + n));
            assert!(rates.allow(flood, "/v1/pair/request", 300 + u64::from(n % 30)));
        }
        let person = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5));
        assert!(
            rates.allow(person, "/v1/pair/request", 340),
            "a person's first request"
        );
        assert!(
            rates.allow(person, "/v1/pair/poll", 341),
            "and its first poll"
        );
        // A new address is still counted with the table full.
        let other = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 6));
        let taken = (0..61)
            .filter(|_| rates.allow(other, "/v1/pair/request", 342))
            .count();
        assert_eq!(taken, 60);
        assert_eq!(rates.pairing.len(), RATE_ADDRESSES);
        // The account paths keep their own table and its cap.
        assert!(rates.account.is_empty());
        assert!(rates.allow(person, "/v1/agent/account/login", 342));
    }
}

#[cfg(test)]
mod w16_current_account_tests {
    use super::*;

    #[test]
    fn i9895_a_list_of_worlds_that_cannot_be_read_is_the_stores_fault_not_the_creators() {
        use crate::directory::store::{Memory, Store as ObjectStore, When};
        use crate::worlds::list::Worlds;
        let memory: &'static (dyn ObjectStore + Send + Sync) =
            Box::leak(Box::new(Memory::default()));
        memory
            .put(crate::worlds::list::KEY, b"torn", When::Absent)
            .unwrap();
        let app = App {
            store: Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(
                    memory,
                    replica::encode::Name::new("fixture").unwrap(),
                ),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let ask = |grant: String| {
            let req = Request {
                method: "POST".into(),
                path: "/v1/mailbox/prayers".into(),
                bearer: None,
                soul: Some(grant),
                creator: None,
                pictures: true,
                body: json!({"prayers": {"n": 1}}).to_string().into_bytes(),
            };
            prayers(&req, &app).1["reply"]["refused"].clone()
        };
        assert_eq!(ask(format!("creator-{}-1", "4d".repeat(16))), "store");
        assert_eq!(ask("nobody".into()), "prayer.not-the-creator");
    }

    #[test]
    fn w16_view_and_prayers_use_current_owner_preserving_ordinary_soul() {
        use crate::directory::store::{Memory, Store as ObjectStore, When};
        use crate::worlds::{create::NameRecord, list::Worlds};
        use replica::{
            encode::{Name, to_hex},
            ids::{Id, Scope},
        };
        let memory: &'static (dyn ObjectStore + Send + Sync) =
            Box::leak(Box::new(Memory::default()));
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        let b = accounts.sign_in(TEST_ISSUER, "next", 0).unwrap();
        let old = super::super::view::grant_text("creator", a.principal);
        let new = super::super::view::grant_text("creator", b.principal);
        let soul = super::super::view::grant_text("soul", Id::new(Scope([5; 16]), 0).unwrap());
        accounts.own(&a.account, &old, None).unwrap();
        accounts.own(&a.account, &soul, None).unwrap();
        accounts.own(&b.account, &new, None).unwrap();
        let name = NameRecord {
            name: "eden".into(),
            lineage: [6; 16],
            zone: Id::new(Scope([7; 16]), 0).unwrap(),
            creator: a.principal,
            source: [8; 16],
        };
        memory
            .put(
                &NameRecord::key("eden"),
                &name.to_bytes().unwrap(),
                When::Absent,
            )
            .unwrap();
        memory.put(crate::worlds::list::KEY,&serde_json::to_vec(&json!({"worlds":[{"name":"eden","lineage":to_hex(&name.lineage),"zone":super::super::principal_text(name.zone),"creator":super::super::principal_text(a.principal)}]})).unwrap(),When::Absent).unwrap();
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: Some(ViewKey::new(&[1; 32])),
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(memory, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let request = |who: &str| Request {
            method: "POST".into(),
            path: "/v1/account/view-token".into(),
            bearer: None,
            soul: None,
            creator: None,
            pictures: true,
            body: json!({"name":who}).to_string().into_bytes(),
        };
        assert_eq!(
            route(&request("first"), &app).1["owned"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let worlds = app.worlds.as_ref().unwrap();
        let offer_request = Request {
            method: "POST".into(),
            path: "/v1/worlds/handoff/offer".into(),
            bearer: Some("test:first".into()),
            soul: None,
            creator: None,
            pictures: true,
            body: json!({"world":"eden"}).to_string().into_bytes(),
        };
        let (status, code, _) = route(&offer_request, &app);
        assert_eq!(status, 200, "an existing reserved world may be handed over");
        let invalid = Request {
            body: json!({"world":"../eden"}).to_string().into_bytes(),
            ..offer_request
        };
        assert_eq!(route(&invalid, &app).0, 400, "syntax is still rejected");
        let p = worlds
            .begin_handoff(
                "eden",
                code["code"].as_str().unwrap(),
                &b.account,
                b.principal,
                11,
            )
            .unwrap();
        assert_eq!(creator_worlds_of(&old, &app), Ok(Some(vec![])));
        assert_eq!(creator_worlds_of(&new, &app), Ok(Some(vec![])));
        let pending = route(&request("first"), &app);
        assert_eq!(pending.0, 200);
        assert_eq!(pending.1["owned"], json!([{"grant":soul,"follow":null}]));
        worlds.finish_handoff(&p).unwrap();
        assert_eq!(creator_worlds_of(&old, &app), Ok(Some(vec![])));
        // the new creator's world, and its principal, under which its world's gateway keeps the prayers (#5006 row 15)
        assert_eq!(
            creator_worlds_of(&new, &app),
            Ok(Some(vec![
                to_hex(&name.lineage),
                super::super::prayers::addressed(&new).unwrap()
            ]))
        );
        assert_eq!(
            route(&request("first"), &app).1["owned"],
            pending.1["owned"]
        );
        assert_eq!(
            route(&request("next"), &app).1["owned"],
            json!([{"grant":new,"follow":null}])
        );
        assert_eq!(
            app.store.grants(&a.account).unwrap().len(),
            2,
            "global grant history was not deleted"
        );
    }

    /// #5006: on a directory that could never finish them (no archive initializer, no world authority to publish), an
    /// archive or an acceptance is refused before the world's row changes, so the world stays listed, with its creator.
    #[test]
    fn forsake_a_directory_cannot_finish_is_refused_before_the_row_changes() {
        use crate::directory::store::{Memory, Store as ObjectStore, When};
        use crate::worlds::{create::NameRecord, list::Worlds, list::archive};
        use replica::{
            encode::{Name, to_hex},
            ids::{Id, Scope},
        };
        let memory: &'static (dyn ObjectStore + Send + Sync) =
            Box::leak(Box::new(Memory::default()));
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        accounts.sign_in(TEST_ISSUER, "next", 0).unwrap();
        let name = NameRecord {
            name: "garden".into(),
            lineage: [6; 16],
            zone: Id::new(Scope([7; 16]), 0).unwrap(),
            creator: a.principal,
            source: [8; 16],
        };
        memory
            .put(
                &NameRecord::key("garden"),
                &name.to_bytes().unwrap(),
                When::Absent,
            )
            .unwrap();
        memory.put(crate::worlds::list::KEY,&serde_json::to_vec(&json!({"worlds":[{"name":"garden","lineage":to_hex(&name.lineage),"zone":super::super::principal_text(name.zone),"creator":super::super::principal_text(a.principal)}]})).unwrap(),When::Absent).unwrap();
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: Some(ViewKey::new(&[1; 32])),
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(memory, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let post = |path: &str, who: &str, body: Value| Request {
            method: "POST".into(),
            path: path.into(),
            bearer: Some(format!("test:{who}")),
            soul: None,
            creator: None,
            pictures: true,
            body: body.to_string().into_bytes(),
        };
        let worlds = app.worlds.as_ref().unwrap();
        let archive = post(
            "/v1/worlds/archive",
            "first",
            json!({"world":"garden","confirm":"garden"}),
        );
        let (status, body, _) = route(&archive, &app);
        assert_eq!(
            (status, body),
            (503, json!({"refused":"archive-unavailable"}))
        );
        assert_eq!(archive::get(&memory, "garden").unwrap().state, "active");
        let (status, offer, _) = route(
            &post(
                "/v1/worlds/handoff/offer",
                "first",
                json!({"world":"garden"}),
            ),
            &app,
        );
        assert_eq!(status, 200, "the world is not left archiving: {offer}");
        let accept = post(
            "/v1/worlds/handoff/accept",
            "next",
            json!({"world":"garden","code":offer["code"]}),
        );
        let (status, body, _) = route(&accept, &app);
        assert_eq!(
            (status, body),
            (503, json!({"refused":"world-authority-required"}))
        );
        let owner = worlds.ownership("garden").unwrap();
        assert_eq!(
            owner.creator,
            Some(a.principal),
            "no pending fence was written"
        );
        assert_eq!(owner.generation, 0);
        assert_eq!(
            route(
                &post(
                    "/v1/worlds/handoff/cancel",
                    "first",
                    json!({"world":"garden"})
                ),
                &app
            )
            .0,
            200,
            "the creator still holds the world"
        );
    }
}

#[cfg(test)]
mod view_token_reads_tests {
    use super::*;
    use crate::directory::store::{Memory, Object, R, Store as ObjectStore, When};
    use crate::worlds::{create::NameRecord, list::Worlds};
    use replica::{
        encode::{Name, to_hex},
        ids::{Id, Scope},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// The directory's bucket as the page meets it: each read takes the bucket's measured median (0.14 s, s3.rs's
    /// `HEDGE` note), and is counted.
    struct Bucket {
        objects: Memory,
        reads: AtomicUsize,
        /// Reads of the list's own object (#7591).
        lists: AtomicUsize,
        /// Reads in flight now, and the most at once (#8068).
        reading: AtomicUsize,
        most_reading: AtomicUsize,
    }

    const READ: Duration = Duration::from_millis(140);

    impl ObjectStore for Bucket {
        fn get(&self, key: &str) -> R<Option<Object>> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            if key == crate::worlds::list::KEY {
                self.lists.fetch_add(1, Ordering::SeqCst);
            }
            let now = self.reading.fetch_add(1, Ordering::SeqCst) + 1;
            self.most_reading.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(READ);
            self.reading.fetch_sub(1, Ordering::SeqCst);
            self.objects.get(key)
        }
        fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
            self.objects.put(key, bytes, when)
        }
        fn delete(&self, key: &str) -> R<()> {
            self.objects.delete(key)
        }
    }

    /// #7586: a view token for a creator reads the list and that creator's own worlds, never every world's record: 40
    /// other creators' worlds on the list cost its exchange nothing.
    #[test]
    #[allow(clippy::disallowed_methods)] // The exchange's time on a bucket of the measured speed is wall time.
    fn i7586_a_view_token_reads_the_list_and_the_creators_own_worlds_alone() {
        let bucket: &'static Bucket = Box::leak(Box::new(Bucket {
            objects: Memory::default(),
            reads: AtomicUsize::new(0),
            lists: AtomicUsize::new(0),
            reading: AtomicUsize::new(0),
            most_reading: AtomicUsize::new(0),
        }));
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        let creator = super::super::view::grant_text("creator", a.principal);
        accounts.own(&a.account, &creator, None).unwrap();
        let mut rows = Vec::new();
        for n in 0..41u8 {
            let record = NameRecord {
                name: format!("world-{n}"),
                lineage: [n; 16],
                zone: Id::new(Scope([n; 16]), 1).unwrap(),
                // The last world is the account's; the 40 before it another creator's each.
                creator: if n == 40 {
                    a.principal
                } else {
                    Id::new(Scope([n; 16]), 0).unwrap()
                },
                source: [8; 16],
            };
            bucket
                .objects
                .put(
                    &NameRecord::key(&record.name),
                    &record.to_bytes().unwrap(),
                    When::Absent,
                )
                .unwrap();
            rows.push(
                json!({"name": record.name, "lineage": to_hex(&record.lineage),
                "zone": principal_text(record.zone), "creator": principal_text(record.creator)}),
            );
        }
        bucket
            .objects
            .put(
                crate::worlds::list::KEY,
                &serde_json::to_vec(&json!({ "worlds": rows })).unwrap(),
                When::Absent,
            )
            .unwrap();
        let store: &'static (dyn ObjectStore + Send + Sync) = bucket;
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: Some(ViewKey::new(&[1; 32])),
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(store, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let request = Request {
            method: "POST".into(),
            path: "/v1/account/view-token".into(),
            bearer: None,
            soul: None,
            creator: None,
            pictures: true,
            body: json!({"name": "first"}).to_string().into_bytes(),
        };
        let started = Instant::now();
        let (status, body, _) = route(&request, &app);
        let took = started.elapsed();
        eprintln!(
            "#7586 view token: {} bucket reads, {:.2} s",
            bucket.reads.load(Ordering::SeqCst),
            took.as_secs_f64()
        );
        assert_eq!(status, 200);
        assert_eq!(body["owned"], json!([{"grant": creator, "follow": null}]));
        assert_eq!(
            bucket.reads.load(Ordering::SeqCst),
            2,
            "the list, and the account's one world's record"
        );
    }

    /// #8068: a view token for an account that owns worlds, on a list of a generous production size (2,000 rows; the
    /// account owns ten of them, as a creator with no world limit may). Its worlds' name records are read side by side
    /// and kept (a record never changes for its lineage), so the first exchange costs the list and one round of
    /// record reads, and every later one the list alone.
    #[test]
    #[allow(clippy::disallowed_methods)] // The exchange's time on a bucket of the measured speed is wall time.
    fn i8068_a_view_token_on_a_production_sized_list_reads_its_worlds_records_once() {
        let bucket: &'static Bucket = Box::leak(Box::new(Bucket {
            objects: Memory::default(),
            reads: AtomicUsize::new(0),
            lists: AtomicUsize::new(0),
            reading: AtomicUsize::new(0),
            most_reading: AtomicUsize::new(0),
        }));
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        let creator = super::super::view::grant_text("creator", a.principal);
        accounts.own(&a.account, &creator, None).unwrap();
        const ROWS: u16 = 2000;
        const OWNED: u16 = 10;
        let mut rows = Vec::new();
        for n in 0..ROWS {
            let id = |k: u8| {
                let mut s = [k; 16];
                s[..2].copy_from_slice(&n.to_be_bytes());
                s
            };
            let record = NameRecord {
                name: format!("world-{n}"),
                lineage: id(1),
                zone: Id::new(Scope(id(2)), 1).unwrap(),
                // Every 200th world is the account's; the rest another creator's each.
                creator: if n % (ROWS / OWNED) == 0 {
                    a.principal
                } else {
                    Id::new(Scope(id(3)), 0).unwrap()
                },
                source: [8; 16],
            };
            bucket
                .objects
                .put(
                    &NameRecord::key(&record.name),
                    &record.to_bytes().unwrap(),
                    When::Absent,
                )
                .unwrap();
            rows.push(json!({"name": record.name, "label": format!("A world {n}"), "template": "eden-2026",
                "lineage": to_hex(&record.lineage), "zone": principal_text(record.zone),
                "creator": principal_text(record.creator), "made": 1_790_000_000 + u64::from(n),
                "machine": "m1", "ready": true, "welcome": "Welcome, walk in and look around."}));
        }
        let list = serde_json::to_vec(&json!({ "worlds": rows })).unwrap();
        bucket
            .objects
            .put(crate::worlds::list::KEY, &list, When::Absent)
            .unwrap();
        let store: &'static (dyn ObjectStore + Send + Sync) = bucket;
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: Some(ViewKey::new(&[1; 32])),
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(store, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let request = Request {
            method: "POST".into(),
            path: "/v1/account/view-token".into(),
            bearer: None,
            soul: None,
            creator: None,
            pictures: true,
            body: json!({"name": "first"}).to_string().into_bytes(),
        };
        let exchange = |which: &str| {
            let before = bucket.reads.load(Ordering::SeqCst);
            let started = Instant::now();
            let (status, body, _) = route(&request, &app);
            let took = started.elapsed();
            let reads = bucket.reads.load(Ordering::SeqCst) - before;
            let most = bucket.most_reading.swap(0, Ordering::SeqCst);
            eprintln!(
                "#8068 view token, {which}: {} rows ({} KB list), {OWNED} owned, {reads} bucket reads, at most {} at \
                 once, {:.3} s ({:.1} ms besides the bucket's {:.0} ms a round)",
                ROWS,
                list.len() / 1024,
                most,
                took.as_secs_f64(),
                // The list's read, then the records' reads in rounds of `most` at once.
                took.saturating_sub(READ * (1 + (reads - 1).div_ceil(most.max(1))) as u32)
                    .as_secs_f64()
                    * 1e3,
                READ.as_secs_f64() * 1e3,
            );
            assert_eq!(status, 200);
            assert_eq!(body["owned"], json!([{"grant": creator, "follow": null}]));
            (reads, most)
        };
        let (first, together) = exchange("first");
        assert_eq!(
            first,
            1 + OWNED as usize,
            "the list, and each owned world's record"
        );
        assert!(
            together > 1,
            "the owned worlds' records are read side by side, not one after another"
        );
        let (again, _) = exchange("again");
        assert_eq!(again, 1, "the list alone: the records are kept");
    }

    /// #7591 review: one creator's world whose ownership cannot be read (no name record: a torn or bad row) drops that
    /// creator's grant from the view token alone; the other creator keeps its grant.
    #[test]
    fn i7591_a_bad_row_drops_only_its_own_creators_grant() {
        let objects = Memory::default();
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        let other = Id::new(Scope([9; 16]), 0).unwrap();
        let (good, bad) = (
            super::super::view::grant_text("creator", a.principal),
            super::super::view::grant_text("creator", other),
        );
        for g in [&good, &bad] {
            accounts.own(&a.account, g, None).unwrap();
        }
        let record = NameRecord {
            name: "world-1".into(),
            lineage: [1; 16],
            zone: Id::new(Scope([1; 16]), 1).unwrap(),
            creator: a.principal,
            source: [8; 16],
        };
        objects
            .put(
                &NameRecord::key(&record.name),
                &record.to_bytes().unwrap(),
                When::Absent,
            )
            .unwrap();
        // The other creator's world is on the list with no name record: its ownership cannot be read.
        let rows = json!([
            {"name": record.name, "lineage": to_hex(&record.lineage), "zone": principal_text(record.zone),
             "creator": principal_text(a.principal)},
            {"name": "world-2", "lineage": to_hex(&[2; 16]),
             "zone": principal_text(Id::new(Scope([2; 16]), 1).unwrap()), "creator": principal_text(other)},
        ]);
        objects
            .put(
                crate::worlds::list::KEY,
                &serde_json::to_vec(&json!({ "worlds": rows })).unwrap(),
                When::Absent,
            )
            .unwrap();
        let store: &'static (dyn ObjectStore + Send + Sync) = Box::leak(Box::new(objects));
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: Some(ViewKey::new(&[1; 32])),
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(store, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let request = Request {
            method: "POST".into(),
            path: "/v1/account/view-token".into(),
            bearer: None,
            soul: None,
            creator: None,
            pictures: true,
            body: json!({"name": "first"}).to_string().into_bytes(),
        };
        let (status, body, _) = route(&request, &app);
        assert_eq!(status, 200);
        assert_eq!(
            body["owned"],
            json!([{"grant": good, "follow": null}]),
            "the good creator keeps its grant; the bad row's creator alone loses its"
        );
    }

    /// #7591: a view token for an account with two creator grants reads the list once, and each grant's own world's
    /// record: never the list once a grant.
    #[test]
    fn i7591_a_view_token_for_two_creator_grants_reads_the_list_once() {
        let bucket: &'static Bucket = Box::leak(Box::new(Bucket {
            objects: Memory::default(),
            reads: AtomicUsize::new(0),
            lists: AtomicUsize::new(0),
            reading: AtomicUsize::new(0),
            most_reading: AtomicUsize::new(0),
        }));
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        let other = Id::new(Scope([9; 16]), 0).unwrap();
        let grants = [
            super::super::view::grant_text("creator", a.principal),
            super::super::view::grant_text("creator", other),
        ];
        for g in &grants {
            accounts.own(&a.account, g, None).unwrap();
        }
        let mut rows = Vec::new();
        for (n, creator) in [(1u8, a.principal), (2, other)] {
            let record = NameRecord {
                name: format!("world-{n}"),
                lineage: [n; 16],
                zone: Id::new(Scope([n; 16]), 1).unwrap(),
                creator,
                source: [8; 16],
            };
            bucket
                .objects
                .put(
                    &NameRecord::key(&record.name),
                    &record.to_bytes().unwrap(),
                    When::Absent,
                )
                .unwrap();
            rows.push(
                json!({"name": record.name, "lineage": to_hex(&record.lineage),
                "zone": principal_text(record.zone), "creator": principal_text(record.creator)}),
            );
        }
        bucket
            .objects
            .put(
                crate::worlds::list::KEY,
                &serde_json::to_vec(&json!({ "worlds": rows })).unwrap(),
                When::Absent,
            )
            .unwrap();
        let store: &'static (dyn ObjectStore + Send + Sync) = bucket;
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: Some(ViewKey::new(&[1; 32])),
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(store, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let request = Request {
            method: "POST".into(),
            path: "/v1/account/view-token".into(),
            bearer: None,
            soul: None,
            creator: None,
            pictures: true,
            body: json!({"name": "first"}).to_string().into_bytes(),
        };
        let (status, body, _) = route(&request, &app);
        assert_eq!(status, 200);
        assert_eq!(body["owned"].as_array().map(Vec::len), Some(2), "{body}");
        assert_eq!(bucket.lists.load(Ordering::SeqCst), 1, "the list, once");
        assert_eq!(
            bucket.reads.load(Ordering::SeqCst),
            3,
            "the list, and each grant's one world's record"
        );
    }
}

#[cfg(test)]
mod own_worlds_tests {
    use super::*;
    use crate::directory::store::{Memory, Store as ObjectStore, When};
    use crate::worlds::{create::NameRecord, list::Worlds};
    use replica::{
        encode::{Name, to_hex},
        ids::{Id, Scope},
    };

    /// #7589: `POST /v1/worlds/mine` lists the signed-in creator's own worlds, an unlisted one too, and nobody else's;
    /// signed out it is refused.
    #[test]
    fn i7589_own_worlds_are_the_callers_unlisted_ones_too() {
        let memory: &'static (dyn ObjectStore + Send + Sync) =
            Box::leak(Box::new(Memory::default()));
        let accounts = Store::open(std::path::Path::new(":memory:")).unwrap();
        let a = accounts.sign_in(TEST_ISSUER, "first", 0).unwrap();
        let b = accounts.sign_in(TEST_ISSUER, "next", 0).unwrap();
        let mut rows = Vec::new();
        for (n, name, creator, unlisted) in [
            (1u8, "garden", a.principal, false),
            (2, "fd-god-a", a.principal, true),
            (3, "elsewhere", b.principal, true),
        ] {
            let record = NameRecord {
                name: name.into(),
                lineage: [n; 16],
                zone: Id::new(Scope([n; 16]), 1).unwrap(),
                creator,
                source: [8; 16],
            };
            memory
                .put(
                    &NameRecord::key(name),
                    &record.to_bytes().unwrap(),
                    When::Absent,
                )
                .unwrap();
            rows.push(json!({"name": name, "lineage": to_hex(&record.lineage),
                "zone": principal_text(record.zone), "creator": principal_text(creator), "unlisted": unlisted}));
        }
        memory
            .put(
                crate::worlds::list::KEY,
                &serde_json::to_vec(&json!({ "worlds": rows })).unwrap(),
                When::Absent,
            )
            .unwrap();
        let app = App {
            store: accounts,
            verifier: None,
            test_sign_in: true,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                crate::directory::Directory::new(memory, Name::new("fixture").unwrap()),
                std::collections::BTreeMap::new(),
                Box::new(|_| Ok(())),
            )),
        };
        let mine = |bearer: Option<&str>| {
            let (status, body, _) = route(
                &Request {
                    method: "POST".into(),
                    path: "/v1/worlds/mine".into(),
                    bearer: bearer.map(str::to_string),
                    soul: None,
                    creator: None,
                    pictures: true,
                    body: Vec::new(),
                },
                &app,
            );
            let names: Vec<String> = body["worlds"]
                .as_array()
                .map(|w| {
                    w.iter()
                        .filter_map(|r| r["name"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            (status, names, body)
        };
        let (status, names, _) = mine(Some("test:first"));
        assert_eq!(
            (status, names),
            (200, vec!["garden".into(), "fd-god-a".into()])
        );
        let (_, names, _) = mine(Some("test:next"));
        assert_eq!(names, vec!["elsewhere".to_string()]);
        let (status, _, body) = mine(None);
        assert_eq!((status, body), (401, json!({"refused": "token-missing"})));
    }
}

#[cfg(test)]
mod serving_tests {
    use super::*;

    fn app() -> App {
        App {
            store: Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        }
    }

    fn answer(mut c: TcpStream) -> String {
        let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        out
    }

    /// An answer is one write: a refusal's connection is closed with its request unread, and what was not sent by then
    /// is lost, so an answer written in pieces reached some callers as a dropped line.
    #[test]
    fn an_answer_is_written_at_once() {
        struct Pieces(Vec<String>);
        impl Write for Pieces {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.push(String::from_utf8(b.to_vec()).unwrap());
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        for origin in [None, Some("https://example.com")] {
            let mut out = Pieces(Vec::new());
            let body = r#"{"refused":"not-a-listed-machine"}"#;
            respond_as(&mut out, 403, "application/json", body, "no-store", origin).unwrap();
            assert_eq!(out.0.len(), 1, "{:?}", out.0);
            assert!(out.0[0].starts_with("HTTP/1.1 403 Forbidden\r\n"));
            assert!(out.0[0].ends_with(&format!("\r\n\r\n{body}")));
        }
    }

    fn ask(c: &mut TcpStream) {
        write!(c, "GET /v1/nothing HTTP/1.1\r\ncontent-length: 0\r\n\r\n").unwrap();
    }

    /// #6585 A4: with the limit lowered to one, a connection while one is being answered gets `503 busy` from the
    /// accept loop, at once and with nothing read, and the listener serves the next one after that handler ends.
    #[test]
    fn a4_6585_over_the_limit_a_connection_is_answered_busy_and_the_listener_goes_on() {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = listener.local_addr().unwrap();
        let app = Arc::new(app());
        std::thread::spawn(move || serve(listener, &app, 1));
        // The first is taken and its handler waits for its request.
        let mut first = TcpStream::connect(at).unwrap();
        let over = answer(TcpStream::connect(at).unwrap());
        assert!(over.starts_with("HTTP/1.1 503"), "{over}");
        assert!(over.contains(r#"{"refused":"busy"}"#), "{over}");
        ask(&mut first);
        let served = answer(first);
        assert!(served.starts_with("HTTP/1.1 404"), "{served}");
        // Its handler's count goes down as its thread ends, a moment after its answer is read.
        let mut next = String::new();
        for _ in 0..100 {
            let mut c = TcpStream::connect(at).unwrap();
            ask(&mut c);
            // A busy answer may be reset away, the request unread; either way, it is asked again.
            next = answer(c);
            if next.starts_with("HTTP/1.1 404") {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(next.starts_with("HTTP/1.1 404"), "{next}");
    }

    /// #7520: the directory started with a private address that comes up only after a delay (its first binds fail as
    /// an address not up yet) serves its own listener at once and the private one once the address exists; nothing
    /// ends meanwhile, and the wait is said on its log. #7712: the private address's port is held by the test from
    /// the start and handed to the fifth bind, never let go, so a test running beside it cannot take it while the
    /// binds fail; each step waits on the listener's state (the fifth bind, the handover), never on time.
    #[test]
    fn t7520_a_private_address_that_comes_up_late_is_served_once_it_is() {
        let own = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let own_at = own.local_addr().unwrap();
        // a port of loopback, held from now on, stands in for the machine's listed address
        let held = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = held.local_addr().unwrap();
        let held = Mutex::new(Some(held));
        let (open, gate) = std::sync::mpsc::channel::<()>();
        let (handed, handover) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let tries = Arc::new(AtomicUsize::new(0));
        let t = tries.clone();
        let bind = move |a: std::net::SocketAddr| {
            assert_eq!(a, at);
            if t.fetch_add(1, Ordering::SeqCst) < 4 {
                return Err(std::io::Error::from(std::io::ErrorKind::AddrNotAvailable));
            }
            // the address comes up when the test says so
            let _ = gate.lock().unwrap().recv();
            let l = held.lock().unwrap().take();
            let _ = handed.send(());
            l.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::AddrInUse))
        };
        let private = listen::first_with(at, &bind).unwrap();
        assert!(matches!(private, listen::Private::Later(_)), "{private:?}");
        let log = Arc::new(Mutex::new(Vec::<u8>::new()));
        let mut a = app();
        a.log = Mutex::new(Box::new(Shared(log.clone())));
        let app = Arc::new(a);
        serve_private(private, Arc::new(|peer| peer.is_loopback()), &app, bind);
        let served = app.clone();
        std::thread::spawn(move || serve(own, &served, 4));
        // its own listener answers at once, while the private address is not up
        let mut c = TcpStream::connect(own_at).unwrap();
        ask(&mut c);
        assert!(answer(c).starts_with("HTTP/1.1 404"));
        let said = String::from_utf8(log.lock().unwrap().clone()).unwrap();
        assert!(!said.contains("is up after"), "not up yet: {said}");
        // once the address is up, the private listener answers a listed machine
        open.send(()).unwrap();
        handover
            .recv_timeout(Duration::from_secs(30))
            .expect("the fifth bind takes the address");
        let mut c = TcpStream::connect(at).expect("the private listener once its address is up");
        write!(c, "GET /v1/worlds HTTP/1.1\r\ncontent-length: 0\r\n\r\n").unwrap();
        let got = answer(c);
        assert!(
            got.contains("not-on-this-address"),
            "the private listener's rule: {got}"
        );
        assert_eq!(tries.load(Ordering::SeqCst), 5);
        let said = String::from_utf8(log.lock().unwrap().clone()).unwrap();
        assert!(
            said.contains("is not up yet") && said.contains("is up after 5 tries"),
            "{said}"
        );
    }

    /// A log both the test and the directory hold.
    struct Shared(Arc<Mutex<Vec<u8>>>);
    impl Write for Shared {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// #6539: on the private listener a source the machines list does not name is answered `403` at once and closed,
    /// with no thread started for it, however many there are and however slowly they send; a listed one is served the
    /// gateways' paths alone.
    #[test]
    fn t6539_unlisted_senders_hold_nothing_and_a_listed_one_gets_the_gateway_paths_alone() {
        let serving = |listed: Listed| {
            let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
            let at = listener.local_addr().unwrap();
            let app = Arc::new(app());
            std::thread::spawn(move || serve_from(listener, &app, 4, Some(listed)));
            at
        };
        // Not listed: 100 that send nothing and 100 slow senders (a byte, never a whole request), all held open at
        // once. The first are each answered 403; every one is ended by the directory at once (a slow sender's close
        // may reach it as a reset, its byte unread), none held. (Threads are not counted: the tests share the process.)
        let at = serving(Arc::new(|_| false));
        let mut held = Vec::new();
        for k in 0..200 {
            let mut c = TcpStream::connect(at).unwrap();
            if k % 2 == 1 {
                let _ = c.write_all(b"G");
            }
            held.push(c);
        }
        let ended = |mut c: TcpStream| {
            let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
            let mut out = Vec::new();
            match c.read_to_end(&mut out) {
                Ok(_) => Ok(String::from_utf8_lossy(&out).into_owned()),
                Err(e) => Err(e.kind()),
            }
        };
        for (k, c) in held.drain(..).enumerate() {
            let answer = ended(c);
            if k % 2 == 0 {
                let refused = answer.expect("answered");
                assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
                assert!(
                    refused.contains(r#"{"refused":"not-a-listed-machine"}"#),
                    "{refused}"
                );
            } else if let Err(kind) = answer {
                assert!(
                    !matches!(
                        kind,
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ),
                    "a slow sender was held: {kind:?}"
                );
            }
        }
        // Listed: a gateway path is served, another is not.
        let at = serving(Arc::new(|peer| peer.is_loopback()));
        let mut c = TcpStream::connect(at).unwrap();
        write!(c, "GET /v1/worlds HTTP/1.1\r\ncontent-length: 0\r\n\r\n").unwrap();
        let other = answer(c);
        assert!(
            other.starts_with("HTTP/1.1 404") && other.contains("not-on-this-address"),
            "{other}"
        );
        let mut c = TcpStream::connect(at).unwrap();
        write!(
            c,
            "GET /v1/mailbox/open HTTP/1.1\r\ncontent-length: 0\r\n\r\n"
        )
        .unwrap();
        let mailbox = answer(c);
        assert!(
            !mailbox.contains("not-on-this-address") && !mailbox.contains("not-a-listed-machine"),
            "{mailbox}"
        );
    }
}

#[cfg(test)]
mod request_log_tests {
    use super::*;

    /// Each gateway with an agent signed in reads the open messages every second; the reads that find none are
    /// counted and told once a minute, not logged one by one. A read that finds a message, and every other request,
    /// is logged as before.
    #[test]
    fn empty_mailbox_reads_are_told_once_a_minute() {
        let mut log = RequestLog::default();
        let mut lines = Vec::new();
        // 17 gateways, each reading once a second, for two minutes
        for second in 0..120 {
            for _ in 0..17 {
                lines.extend(log.line("GET", "/v1/mailbox/open", 200, EMPTY_READ, 1_000 + second));
            }
        }
        assert_eq!(
            lines,
            [format!(
                "directoryd: GET /v1/mailbox/open 200 {EMPTY_READ}, {} times in the last 60 s\n",
                17 * 60 + 1
            )],
            "one line for the first minute; the second minute is not over until a read after it"
        );
        assert_eq!(
            log.line("GET", "/v1/mailbox/open", 200, "1 open 0 answers", 1_120)
                .as_deref(),
            Some("directoryd: GET /v1/mailbox/open 200 1 open 0 answers\n"),
            "a read that finds a message is logged"
        );
        assert_eq!(
            log.line("GET", "/v1/mailbox/open", 401, "mailbox-key", 1_120)
                .as_deref(),
            Some("directoryd: GET /v1/mailbox/open 401 mailbox-key\n"),
            "a refused read is logged"
        );
        assert_eq!(
            log.line("GET", "/v1/worlds", 200, "list", 1_120).as_deref(),
            Some("directoryd: GET /v1/worlds 200 list\n")
        );
    }

    #[test]
    fn of_more_messages_than_a_gateway_reads_the_newest_are_told() {
        let lines = || ["one\n", "two\n", "three\n"].map(String::from).to_vec();
        assert_eq!(newest(lines(), 14), "one\ntwo\nthree\n");
        assert_eq!(newest(lines(), 13), "two\nthree\n");
        assert_eq!(newest(lines(), 5), "");
    }

    /// A message may wait for hours: what two gateways find again each second is told once, then once a minute.
    #[test]
    fn the_same_messages_found_again_are_not_logged_each_second() {
        let mut log = RequestLog::default();
        let mut read = |n: u32, at| {
            let note = format!("{n} open 0 answers");
            log.line("GET", "/v1/mailbox/open", 200, &note, at)
        };
        let lines: Vec<String> = (0..62)
            .flat_map(|s| [read(1, 1_000 + s), read(2, 1_000 + s)])
            .flatten()
            .collect();
        assert_eq!(
            lines.len(),
            4,
            "two told, the count, and one told again: {lines:?}"
        );
        assert!(
            lines[2].ends_with("as told before, 121 times in the last 60 s\n"),
            "{lines:?}"
        );
    }
}
