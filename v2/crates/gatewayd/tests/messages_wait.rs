//! An owner's message waits in the directory until its Soul's agent answers it (#2753): hours later, and over a restart
//! of the directory, the gateway and the world. The real directory on a store on disk and in-process gateways; the world
//! is a stand-in that answers nothing. The times are the store's own: a message "of hours ago" is put with that time.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use directoryd::accounts::mailbox::{FULL, OPEN_MOST_S, WAITING_MOST};
use directoryd::accounts::serve::{self, key_digest};
use directoryd::accounts::store::Store;
use futures_util::{SinkExt, StreamExt};
use gatewayd::token::{Grant, Token, Tokens, ViewKey};
use gatewayd::{Gateway, Log, mailbox, socket, unix_now, world_link};
use replica::effects::Actor;
use replica::encode::{Name, Value, encode, to_hex};
use replica::ids::{Id, Scope};
use replica::intents::{Hello, PROTOCOL};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixListener};
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const BUILD: [u8; 2] = [0x12, 0x20];
const KEY: [u8; 32] = [0x5a; 32];
const HOUR: u64 = 3600;
/// Longer than the gateway's read of the open messages takes to come round twice.
const ROUND: Duration = Duration::from_millis(2500);

fn soul(n: u64) -> Grant {
    Grant::Actor(Actor::Soul(Id::new(Scope([2; 16]), n).unwrap()))
}

/// A site whose directory, gateway and world can each be started again. The gateway reaches the directory at one address,
/// whichever start of it answers there.
struct Site {
    dir: PathBuf,
    app: Arc<serve::App>,
    starts: usize,
    directory: Arc<Mutex<String>>,
    at: String,
    agent: Token,
    world: JoinSet<()>,
}

impl Site {
    async fn open(name: &str) -> Site {
        let dir = std::env::temp_dir().join(format!("gw-wait-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let directory = Arc::new(Mutex::new(String::new()));
        let front = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = front.local_addr().unwrap().to_string();
        let now_at = directory.clone();
        tokio::spawn(async move {
            while let Ok((mut from, _)) = front.accept().await {
                let to = now_at.lock().unwrap().clone();
                tokio::spawn(async move {
                    if let Ok(mut to) = TcpStream::connect(to).await {
                        let _ = tokio::io::copy_bidirectional(&mut from, &mut to).await;
                    }
                });
            }
        });
        let agent = Token::issue(soul(1)).unwrap();
        let app = directory_on(&dir, 0, &directory);
        let (starts, world) = (0, JoinSet::new());
        let mut site = Site {
            dir,
            app,
            starts,
            directory,
            at,
            agent,
            world,
        };
        site.start_world().await;
        site
    }

    fn store(&self) -> &Store {
        &self.app.store
    }

    /// The directory killed and started again: on what its disk held, since a store's file is one program's alone.
    fn start_directory(&mut self) {
        let of = |n: usize, end: &str| self.dir.join(format!("accounts-{n}.sqlite{end}"));
        for end in ["", "-wal"] {
            std::fs::copy(of(self.starts, end), of(self.starts + 1, end)).unwrap();
        }
        self.starts += 1;
        self.app = directory_on(&self.dir, self.starts, &self.directory);
    }

    /// A world that takes every frame and answers none.
    async fn start_world(&mut self) {
        let path = self.dir.join("w.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        self.world.spawn(async move {
            let mut open = JoinSet::new();
            while let Ok((mut s, _)) = listener.accept().await {
                open.spawn(async move {
                    let mut buf = vec![0u8; 1 << 16];
                    while matches!(s.read(&mut buf).await, Ok(n) if n > 0) {}
                });
            }
        });
    }

    async fn start_gateway(&self) -> (Arc<Gateway>, String) {
        let mut tokens = Tokens::default();
        tokens.add(soul(1), self.agent.hash());
        let log: Log = Arc::new(|_: &str| {});
        let gw = Gateway::new(tokens, BUILD.to_vec(), log);
        let _ = gw.view_key.set(ViewKey::new(KEY));
        let (addr, key) = (self.at.clone(), "k".into());
        let _ = gw.mailbox.set(mailbox::Mailbox { addr, key });
        tokio::spawn(world_link::run(gw.clone(), self.dir.join("w.sock")));
        tokio::spawn(mailbox::run(gw.clone()));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}{}", l.local_addr().unwrap(), socket::PATH);
        tokio::spawn(axum::serve(l, socket::router(gw.clone())).into_future());
        up(&gw, true).await;
        (gw, url)
    }

    /// The agent's client, which says as it connects that it knows a message may wait.
    async fn agent(&self, url: &str) -> Ws {
        connect(url, self.agent.reveal(), true).await
    }

    /// A client released before messages waited: it says nothing of it.
    async fn released(&self, url: &str) -> Ws {
        connect(url, self.agent.reveal(), false).await
    }
}

/// A directory on the store of its start `n`, and its address told.
fn directory_on(dir: &std::path::Path, n: usize, at: &Mutex<String>) -> Arc<serve::App> {
    let app = Arc::new(serve::App {
        store: Store::open(&dir.join(format!("accounts-{n}.sqlite"))).unwrap(),
        verifier: None,
        test_sign_in: false,
        view_key: None,
        origin: None,
        mailbox_key: Some(key_digest("k")),
        pairing: None,
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    });
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    *at.lock().unwrap() = l.local_addr().unwrap().to_string();
    let served = app.clone();
    std::thread::spawn(move || serve::run(l, served));
    app
}

async fn up(gw: &Gateway, want: bool) {
    for _ in 0..2000 {
        if gw.link.up() == want {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the gateway's link to its world never was {want}");
}

async fn connect(url: &str, token: &str, waits: bool) -> Ws {
    let mut req = url.into_client_request().unwrap();
    if waits {
        let waits = "waits".parse().unwrap();
        req.headers_mut().insert("souls-mail", waits);
    }
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL,
        build: BUILD.to_vec(),
        refused: None,
        other: None,
    };
    let hello = hello.to_bytes().unwrap();
    ws.send(Message::Binary(hello.into())).await.unwrap();
    let sign_in = BTreeMap::from([(1, Value::Text(Name::new(token).unwrap()))]);
    let sign_in = encode(&Value::Map(sign_in)).unwrap();
    ws.send(Message::Binary(sign_in.into())).await.unwrap();
    for _ in 0..2 {
        assert!(matches!(ws.next().await, Some(Ok(Message::Binary(_)))));
    }
    ws
}

async fn page(url: &str) -> Ws {
    let body = format!("view.{}.{}", unix_now() + 600, soul(1).to_text());
    let mac = to_hex(&ViewKey::new(KEY).mac(body.as_bytes()));
    connect(url, &format!("{body}.{mac}"), false).await
}

async fn say(ws: &mut Ws, text: &str) {
    ws.send(Message::Text(text.to_owned().into()))
        .await
        .unwrap();
}

/// The text frames of the named kind that `ws` is given within `wait`.
async fn given(ws: &mut Ws, kind: &str, wait: Duration) -> Vec<String> {
    let (first, until) = (format!("{{\"{kind}\""), tokio::time::Instant::now() + wait);
    let mut all = Vec::new();
    while let Ok(Some(Ok(m))) = tokio::time::timeout_at(until, ws.next()).await {
        match m {
            Message::Text(t) if t.starts_with(&first) => all.push(t.as_str().to_owned()),
            _ => {}
        }
    }
    all
}

fn has(frame: &str, id: &str) -> bool {
    frame.contains(&format!("\"id\":\"{id}\""))
}

#[tokio::test]
async fn a_message_left_hours_ago_is_given_after_the_directory_the_gateway_and_the_world_started_again()
 {
    let mut site = Site::open("restarts").await;
    let at = unix_now() - 9 * HOUR;
    let put = site
        .store()
        .mail_put(&soul(1).to_text(), "come to the library", at);
    let id = put.unwrap().unwrap();
    // One for a Soul whose agent is not here is never in the answer.
    let other = site
        .store()
        .mail_put(&soul(2).to_text(), "wave", at)
        .unwrap()
        .unwrap();

    let (gw, url) = site.start_gateway().await;
    let mut ws = site.agent(&url).await;
    let is_it = |got: &[String], when: &str| {
        assert_eq!(got.len(), 1, "once, {when}: {got:?}");
        assert!(
            has(&got[0], &id) && got[0].contains(mailbox::WAITS),
            "{when}: {got:?}"
        );
        assert!(
            got[0].contains(&format!("\"at\":{at}")),
            "the time it was written: {got:?}"
        );
    };
    is_it(&given(&mut ws, "mail", ROUND).await, "at the sign-in");
    assert_eq!(gw.agents_here(), soul(1).to_text());

    // The directory starts again: nothing is given twice to a client that stayed.
    site.start_directory();
    assert_eq!(given(&mut ws, "mail", ROUND).await, Vec::<String>::new());

    // The world starts again: its clients sign in again, and are given it again.
    site.world.shutdown().await;
    up(&gw, false).await;
    site.start_world().await;
    up(&gw, true).await;
    let mut ws = site.agent(&url).await;
    is_it(
        &given(&mut ws, "mail", ROUND).await,
        "after the world's restart",
    );

    // Another gateway in the place of the first.
    drop(ws);
    let (_gw, url) = site.start_gateway().await;
    let (mut ws, mut page) = (site.agent(&url).await, page(&url).await);
    is_it(
        &given(&mut ws, "mail", ROUND).await,
        "after the gateway's restart",
    );

    // A client that knows a message may wait reads it: it keeps waiting, and its answer, hours old or not, is taken.
    say(
        &mut ws,
        &format!(r#"{{"read":{{"id":"{id}","waits":true}}}}"#),
    )
    .await;
    tokio::time::sleep(ROUND).await;
    assert_eq!(site.store().mail(&id).unwrap().unwrap().ends, None);
    let close = format!(
        r#"{{"close":{{"id":"{id}","state":"done","outcome":"arrived","reply":"Here."}}}}"#
    );
    say(&mut ws, &close).await;
    assert_eq!(given(&mut page, "close", ROUND).await, [close]);
    drop(ws);
    let mut ws = site.agent(&url).await;
    assert_eq!(
        given(&mut ws, "mail", ROUND).await,
        Vec::<String>::new(),
        "answered once"
    );
    assert_eq!(site.store().mail(&other).unwrap().unwrap().state, "open");
    let _ = std::fs::remove_dir_all(&site.dir);
}

/// A released client says nothing of waiting as it connects, and lets a message go by itself 15 minutes after it was given,
/// read or not: the directory ends it then too, and the owner's page is told that it does. A client that knows waiting,
/// in its place before that, has it wait again.
#[tokio::test]
async fn a_message_given_to_a_client_that_knows_no_waiting_ends_fifteen_minutes_after_it_was_given()
{
    let site = Site::open("released").await;
    let put = |words: &str| {
        let at = unix_now() - 9 * HOUR;
        let put = site.store().mail_put(&soul(1).to_text(), words, at);
        put.unwrap().unwrap()
    };
    let (id, quoted) = (put("come to the library"), put("say \"waits\":true"));
    let ends = |id: &str| site.store().mail(id).unwrap().unwrap().ends;
    let (_gw, url) = site.start_gateway().await;
    let mut page = page(&url).await;
    // What the page is told of the message: when it ends, or that it waits.
    let picked = |rest: &str| format!(r#"{{"mail":{{"id":"{id}","state":"picked"{rest}}}}}"#);
    let of =
        |all: Vec<String>| -> Vec<String> { all.into_iter().filter(|f| has(f, &id)).collect() };
    assert_eq!(of(given(&mut page, "mail", ROUND).await), [""; 0]);
    assert_eq!(ends(&id), None, "given to nobody: it waits");

    let mut ws = site.released(&url).await;
    assert_eq!(given(&mut ws, "mail", ROUND).await.len(), 2);
    let end = ends(&id).expect("it has an end, and nobody read it");
    assert!(
        end.abs_diff(unix_now() + OPEN_MOST_S) < 10,
        "15 minutes from when it was given: {end}"
    );
    assert!(ends(&quoted).is_some());
    let told = of(given(&mut page, "mail", ROUND).await);
    assert_eq!(told, [picked(r#","ends":900"#)]);

    // The same client again, twice: given again, its end where it was.
    for _ in 0..2 {
        drop(ws);
        ws = site.released(&url).await;
        let again = of(given(&mut ws, "mail", ROUND).await);
        assert!(
            again.len() == 1 && !again[0].contains(mailbox::WAITS),
            "{again:?}"
        );
        say(&mut ws, &format!(r#"{{"read":{{"id":"{id}"}}}}"#)).await;
    }
    assert_eq!(ends(&id), Some(end), "the end did not move");

    // A client that knows waiting takes the Soul while the old one is there still: it waits, and both pages know.
    given(&mut page, "mail", ROUND).await;
    let mut new = site.agent(&url).await;
    let got = of(given(&mut new, "mail", ROUND).await);
    assert!(got.len() == 1 && got[0].contains(mailbox::WAITS), "{got:?}");
    assert_eq!(ends(&id), None, "the one that knows waiting wins");
    let told = of(given(&mut page, "mail", ROUND).await);
    assert_eq!(told, [picked(r#","waits":true"#)]);

    // An old one alone again; past its end it is over, and no start is given it as new.
    drop((ws, new));
    let mut ws = site.released(&url).await;
    assert_eq!(given(&mut ws, "mail", ROUND).await.len(), 2);
    let end = ends(&id).expect("an end again").max(ends(&quoted).unwrap());
    drop(ws);
    assert!(site.store().mail_open(end).unwrap().is_empty());
    let over = site.store().mail(&id).unwrap().unwrap();
    assert_eq!(over.outcome.as_deref(), Some("expired"));
    let mut ws = site.agent(&url).await;
    assert_eq!(given(&mut ws, "mail", ROUND).await, [""; 0]);
    let _ = std::fs::remove_dir_all(&site.dir);
}

#[tokio::test]
async fn the_owner_takes_a_message_back_and_a_full_box_is_said() {
    let site = Site::open("take").await;
    let (_gw, url) = site.start_gateway().await;
    let (mut ws, mut page) = (site.agent(&url).await, page(&url).await);
    let me = soul(1).to_text();
    say(&mut page, &format!("put {me}\ncome to the library")).await;
    let sent = given(&mut page, "sent", ROUND).await;
    let id = sent[0].split('"').nth(5).unwrap().to_owned();
    assert_eq!(given(&mut ws, "mail", ROUND).await.len(), 1);

    // Another Soul's grant is not the page's to take from.
    say(&mut page, &format!("take {}\n{id}", soul(2).to_text())).await;
    let no = given(&mut page, "take", ROUND).await;
    assert_eq!(
        no,
        [format!(
            r#"{{"take":{{"id":"{id}","refused":"not-yours"}}}}"#
        )]
    );

    say(&mut page, &format!("take {me}\n{id}")).await;
    let close = format!(r#"{{"close":{{"id":"{id}","state":"failed","outcome":"taken-back"}}}}"#);
    assert_eq!(given(&mut page, "close", ROUND).await, [close]);
    assert_eq!(
        given(&mut ws, "taken", ROUND).await,
        [format!(r#"{{"taken":{{"id":"{id}"}}}}"#)]
    );
    say(&mut page, &format!("take {me}\n{id}")).await;
    let over = given(&mut page, "take", ROUND).await;
    assert_eq!(
        over,
        [format!(r#"{{"take":{{"id":"{id}","refused":"over"}}}}"#)]
    );
    drop(ws);
    let mut ws = site.agent(&url).await;
    assert_eq!(
        given(&mut ws, "mail", ROUND).await,
        Vec::<String>::new(),
        "never given again"
    );

    for _ in 0..WAITING_MOST {
        site.store()
            .mail_put(&me, "wave", unix_now())
            .unwrap()
            .unwrap();
    }
    say(&mut page, &format!("put {me}\none more")).await;
    let full = given(&mut page, "sent", ROUND).await;
    assert_eq!(full, [format!(r#"{{"sent":{{"refused":"{FULL}"}}}}"#)]);
    let _ = std::fs::remove_dir_all(&site.dir);
}

/// The directory's half, as a gateway asks it: the messages of the Souls it names alone, all with none named, and which
/// of them wait with no end.
#[tokio::test]
async fn the_directory_tells_the_messages_of_the_souls_it_is_asked_for() {
    let site = Site::open("asked").await;
    let (a, b) = (soul(1).to_text(), soul(2).to_text());
    let put = |s: &str| {
        site.store()
            .mail_put(s, "wave", unix_now())
            .unwrap()
            .unwrap()
    };
    let (of_a, of_b) = (put(&a), put(&b));
    let at = site.at.clone();
    let ask = |method: &'static str, path: &'static str, soul: String, body: String| {
        let at = at.clone();
        async move {
            let mut s = TcpStream::connect(at).await.unwrap();
            let n = body.len();
            let asked = format!(
                "{method} /v1/mailbox/{path} HTTP/1.1\r\nhost: x\r\nauthorization: Bearer k\r\nsouls-soul: {soul}\r\ncontent-length: {n}\r\n\r\n{body}"
            );
            s.write_all(asked.as_bytes()).await.unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).await.unwrap();
            out.split_once("\r\n\r\n").unwrap().1.to_owned()
        }
    };
    let open = |here: String| ask("GET", "open", String::new(), here);
    let all = open(String::new()).await;
    assert!(has(&all, &of_a) && has(&all, &of_b), "{all}");
    assert_eq!(all.matches(mailbox::WAITS).count(), 2, "{all}");
    let mine = open(format!("{a}\n{}", soul(3).to_text())).await;
    assert!(has(&mine, &of_a) && !has(&mine, &of_b), "{mine}");
    let ends = |soul: &str| {
        ask(
            "POST",
            "ends",
            soul.to_owned(),
            format!(r#"{{"id":"{of_a}"}}"#),
        )
    };
    assert_eq!(ends(&b).await, r#"{"ends":false}"#, "another Soul's");
    assert_eq!(ends(&a).await, r#"{"ends":true}"#);
    let mine = open(a.clone()).await;
    assert!(
        has(&mine, &of_a) && !mine.contains(mailbox::WAITS),
        "{mine}"
    );
    let _ = std::fs::remove_dir_all(&site.dir);
}

/// Each release sends one message through every world's gateway (release.sh, `mailbox check`), and no Soul will ever
/// answer it. In a world with a creator and in one without, however often it is done, it is taken, and it is closed when
/// the check ends; so are those that checks stopped on the way left, as many as may wait.
#[tokio::test(flavor = "multi_thread")]
async fn the_releases_own_message_is_taken_in_every_world_and_none_is_left() {
    for creator in [false, true] {
        let site = Site::open(&format!("release-{creator}")).await;
        let (gw, url) = site.start_gateway().await;
        if creator {
            let _ = gw.exchange.set(gatewayd::creator::Exchange {
                creator: Id::new(Scope([9; 16]), 0).unwrap(),
                directory: site.at.clone(),
                authority_required: false,
            });
        }
        let etc = site.dir.join("etc");
        std::fs::create_dir_all(&etc).unwrap();
        std::fs::write(etc.join("view.key"), to_hex(&KEY)).unwrap();
        std::fs::write(etc.join("mailbox.key"), "k\n").unwrap();
        let listen = url.strip_prefix("ws://").unwrap().split('/').next();
        let args = format!(
            "GATEWAYD_ARGS=--listen {} --view-key {} --mailbox {} --mailbox-key {}\n",
            listen.unwrap(),
            etc.join("view.key").display(),
            site.at,
            etc.join("mailbox.key").display()
        );
        std::fs::write(etc.join("gateway-w.env"), args).unwrap();
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/ops/release/release.sh"
        );
        let nobody = format!("soul-{}-0", "f".repeat(32));
        for _ in 0..WAITING_MOST {
            let left = site.store().mail_put(&nobody, "left", unix_now());
            left.unwrap().unwrap();
        }
        let owners = site.store().mail_put(&soul(1).to_text(), "come", unix_now());
        let owners = owners.unwrap().unwrap();
        for n in 1..=25 {
            let mut check = std::process::Command::new("bash");
            check.args([script, "mailbox", "check"]);
            check.env("RELEASE_ETC", &etc);
            let said = tokio::task::spawn_blocking(move || check.output());
            let said = said.await.unwrap().unwrap();
            let out = String::from_utf8_lossy(&said.stdout);
            assert!(
                said.status.success() && out.contains("an owner send is accepted"),
                "creator {creator}, check {n}: {out}{}",
                String::from_utf8_lossy(&said.stderr)
            );
            let open = site.store().mail_open(unix_now()).unwrap();
            let open: Vec<&str> = open.iter().map(|m| m.id.as_str()).collect();
            assert_eq!(open, [owners.as_str()], "creator {creator}, check {n}: what waits");
        }
        let _ = std::fs::remove_dir_all(&site.dir);
    }
}
