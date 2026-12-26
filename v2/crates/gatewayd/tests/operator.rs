//! An operator of the site at a world's gateway (`gatewayd::operator`), with the real directory: only a computer that an
//! account with the role connected as an operator gets a token, and only of the site that gave it; the token edits and
//! handles the world's files, and nothing else, and the log says which file it removed; no line of the tokens file makes
//! one; and what is signed in ends when the role does, while the creator's stays. What the world does with an operator's edits is `worldd/tests/edit_served/operator.rs`.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use directoryd::accounts::{
    b64url, operators, principal_from_text, random, serve, store::Store as Accounts,
};
use directoryd::directory::Directory;
use directoryd::directory::store::{Memory, Store};
use directoryd::pairing::Pairing;
use directoryd::worlds::list::Worlds;
use futures_util::{SinkExt, StreamExt};
use gatewayd::creator::{self, Exchange};
use gatewayd::operator::AGAIN;
use gatewayd::receipts::Receipts;
use gatewayd::token::{Grant, REFUSED, Token, Tokens};
use gatewayd::uploads::Uploads;
use gatewayd::{Gateway, Log, resume, socket};
use replica::edit::wire;
use replica::effects::Actor;
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Hello, Intent, PROTOCOL};
use tokio_tungstenite::tungstenite::Message;

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const BUILD: [u8; 4] = [0x12, 0x20, 0xab, 0xcd];

fn post(at: &str, path: &str, bearer: Option<&str>, body: &str) -> (u16, String) {
    http(at, "POST", path, bearer, body)
}

fn http(at: &str, method: &str, path: &str, bearer: Option<&str>, body: &str) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(at).unwrap();
    let auth = bearer.map_or(String::new(), |b| format!("authorization: Bearer {b}\r\n"));
    let length = body.len();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nhost: {at}\r\n{auth}content-length: {length}\r\nconnection: close\r\n\r\n{body}"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let said = out.split_once("\r\n\r\n").unwrap().1.to_owned();
    (out[9..12].parse().unwrap(), said)
}

fn word<'a>(said: &'a str, key: &str) -> &'a str {
    let rest = said.split_once(&format!("\"{key}\":\"")).map(|(_, r)| r);
    rest.and_then(|r| r.split_once('"'))
        .unwrap_or_else(|| panic!("{key} in {said}"))
        .0
}

/// A site: its directory with the test sign-in, on a store in memory.
struct Site {
    store: &'static Memory,
    at: String,
    /// The lines its gateways logged.
    log: Arc<Mutex<Vec<String>>>,
}

type Person = (String, Id);

impl Site {
    fn open() -> Site {
        let store: &'static Memory = Box::leak(Box::default());
        let shared: &'static (dyn Store + Send + Sync) = store;
        let app = serve::App {
            store: Accounts::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: true,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(
                Pairing::open(
                    std::path::Path::new(":memory:"),
                    None,
                    "https://example.invalid",
                )
                .unwrap(),
            ),
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                Directory::new(shared, Name::new("m1").unwrap()),
                Default::default(),
                Box::new(|_| Ok(())),
            )),
        };
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || serve::run(l, Arc::new(app)));
        Site {
            store,
            at,
            log: Arc::default(),
        }
    }

    fn person(&self, name: &str) -> Person {
        let asked = format!("{{\"name\":\"{name}\"}}");
        let (status, said) = post(&self.at, "/v1/account/test-sign-in", None, &asked);
        assert_eq!(status, 200, "{said}");
        let principal = principal_from_text(word(&said, "principal")).unwrap();
        (word(&said, "account").to_owned(), principal)
    }

    /// What a computer that the test person `name` connects as an operator, and approves as one, asks for a token by.
    fn connect(&self, name: &str) -> String {
        let secret = b64url(&random::<32>());
        let asked = format!(
            r#"{{"agentLabel":"an agent","pollSecret":"{secret}","idempotencyKey":"{}","operator":true,"device":{{"id":"dev_{:0<32}","name":"a computer"}}}}"#,
            b64url(&random::<16>()),
            1,
        );
        let (status, said) = post(&self.at, "/v1/agent/account/login", None, &asked);
        assert_eq!(status, 200, "{said}");
        let id = word(&said, "id");
        let approve = format!("/v1/account/requests/{id}/approve");
        let yes = format!(r#"{{"confirm":true,"operator":true,"test_person":"{name}"}}"#);
        let (status, said) = post(&self.at, &approve, None, &yes);
        assert_eq!(status, 200, "{said}");
        let poll = format!(r#"{{"requestId":"{id}","pollSecret":"{secret}"}}"#);
        let (status, said) = post(&self.at, "/v1/agent/account/requests/poll", None, &poll);
        assert_eq!(status, 200, "{said}");
        format!("operator:{}", word(&said, "token"))
    }

    fn give(&self, (account, principal): &Person) {
        operators::give(self.store, account, *principal, "the test", 1)
            .unwrap()
            .expect("given");
    }

    fn take(&self, (account, _): &Person) {
        operators::take(self.store, account, "the test", 2)
            .unwrap()
            .expect("taken");
    }

    /// A gateway of a world of this site whose creator is `creator`, with `tokens` in its file.
    async fn gateway(&self, creator: Id, tokens: Tokens) -> (Arc<Gateway>, String) {
        let logged = self.log.clone();
        let log: Log = Arc::new(move |l: &str| logged.lock().unwrap().push(l.to_owned()));
        let gw = Gateway::with_receipts(tokens, BUILD.to_vec(), log, Receipts::off());
        let _ = gw.exchange.set(Exchange {
            authority_required: false,
            creator,
            directory: self.at.clone(),
        });
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = tcp.local_addr().unwrap().to_string();
        tokio::spawn(axum::serve(tcp, socket::router(gw.clone())).into_future());
        (gw, base)
    }
}

async fn asked(base: &str, path: &'static str, bearer: &str) -> (u16, String) {
    let (base, bearer) = (base.to_owned(), bearer.to_owned());
    tokio::task::spawn_blocking(move || post(&base, path, Some(&bearer), ""))
        .await
        .unwrap()
}

async fn token(base: &str, session: &str) -> Token {
    let (status, said) = asked(base, creator::PATH, session).await;
    assert_eq!(status, 200, "{said}");
    Token::parse(word(&said, "token")).unwrap()
}

async fn next(ws: &mut Ws) -> Option<Message> {
    tokio::time::timeout(Duration::from_secs(10), ws.next())
        .await
        .expect("within 10 s")
        .and_then(Result::ok)
}

async fn map(ws: &mut Ws) -> BTreeMap<u64, Value> {
    loop {
        if let Message::Binary(b) = next(ws).await.expect("the socket is open") {
            let Value::Map(m) = decode(&b).unwrap().value else {
                panic!("a map")
            };
            return m;
        }
    }
}

/// Signs in with `token`: the socket and the outcome's name.
async fn sign_in(base: &str, token: &Token) -> (Ws, String) {
    let url = format!("ws://{base}{}", socket::PATH);
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL,
        build: BUILD.to_vec(),
        refused: None,
        other: None,
    };
    ws.send(Message::Binary(hello.to_bytes().unwrap().into()))
        .await
        .unwrap();
    map(&mut ws).await;
    let m = BTreeMap::from([(1, Value::Text(Name::new(token.reveal()).unwrap()))]);
    ws.send(Message::Binary(encode(&Value::Map(m)).unwrap().into()))
        .await
        .unwrap();
    match map(&mut ws).await.get(&4) {
        Some(Value::Text(n)) => (ws, n.as_str().to_owned()),
        other => panic!("an outcome's name, not {other:?}"),
    }
}

/// An intent of `actor`'s: an act or an order with a body, or an undo.
fn intent(actor: Actor, sequence: u64, verb: &str, body: Option<Id>) -> Message {
    let parameters = if verb == wire::VERB {
        wire::parameters_of(&wire::Asked::Undo)
    } else {
        BTreeMap::new()
    };
    let i = Intent {
        actor,
        verb: Name::new(verb).unwrap(),
        target: None,
        parameters,
        sequence,
        basis: Version {
            lineage: Scope([7; 16]),
            zone: Id::new(Scope([7; 16]), 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body,
        reflex: false,
    };
    Message::Binary(encode(&i.to_value()).unwrap().into())
}

/// The reason of the next refusal on `ws`.
async fn refusal(ws: &mut Ws) -> String {
    loop {
        if let Some(Value::Map(a)) = map(ws).await.get(&2)
            && let Some(Value::Text(t)) = a.get(&4)
        {
            return t.as_str().to_owned();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_this_sites_word_makes_an_operator_and_it_does_nothing_but_edit() {
    let (site, other) = (Site::open(), Site::open());
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    site.give(&ada);
    let id = replica::operator::of_principal(ada.1).unwrap();
    // Lines for an operator's id in the tokens file, however they came there: read as no token at all.
    let written = Token::issue(Grant::Actor(Actor::Creator(id))).unwrap();
    let agents = Token::issue(Grant::Actor(Actor::Creator(maker.1))).unwrap();
    let lines = [
        (Actor::Creator(id), &written),
        (Actor::Creator(maker.1), &agents),
    ]
    .map(|(a, t)| Tokens::line(Grant::Actor(a), &t.hash()));
    let tokens = Tokens::read(&lines.map(|l| l.trim_end().to_owned()).join("\n")).unwrap();
    assert_eq!(tokens.stored().count(), 1);
    let (_, base) = site.gateway(maker.1, tokens).await;
    assert_eq!(sign_in(&base, &written).await.1, REFUSED);

    // A world of another site: that site's directory gives no role, whoever has one here.
    let creator_there = other.person("Maker");
    other.person("Ada");
    let (_, there) = other.gateway(creator_there.1, Tokens::default()).await;
    let computer = site.connect("Ada");
    let (status, said) = asked(&there, creator::PATH, &computer).await;
    assert_eq!((status, word(&said, "refused")), (401, "session-refused"));
    // Nor does the web sign-in of the very account, nor its connection without the word, nor one nobody approved.
    for (session, status, name) in [
        ("test:Ada", 403, "not-the-creator"),
        ("operator:test:Ada", 401, "session-refused"),
        (&computer["operator:".len()..], 401, "session-refused"),
        ("operator:", 401, "session-refused"),
        ("operator:sacct_nobody", 401, "session-refused"),
    ] {
        let (got, said) = asked(&base, creator::PATH, session).await;
        assert_eq!((got, word(&said, "refused")), (status, name), "{session}");
    }

    let own = token(&base, &computer).await;
    let (mut ws, outcome) = sign_in(&base, &own).await;
    assert_eq!(outcome, resume::STARTED);
    // An operator's sign-in takes nothing from the creator's agent, nor the agent's from it.
    let (mut agent, outcome) = sign_in(&base, &agents).await;
    assert_eq!(outcome, resume::STARTED);
    // It drives no body, does no act, reads no message, and makes no helper.
    let actor = Actor::Creator(id);
    for (n, verb) in [(1, "souls:hold"), (2, "life:wave")] {
        let sent = ws.send(intent(actor, n, verb, Some(maker.1))).await;
        sent.unwrap();
        assert_eq!(refusal(&mut ws).await, gatewayd::operator::EDITS_ONLY);
    }
    ws.send(Message::Text(r#"{"mail": true}"#.into()))
        .await
        .unwrap();
    let said = loop {
        if let Message::Text(t) = next(&mut ws).await.expect("open") {
            break t.to_string();
        }
    };
    assert_eq!(said, r#"{"refused":"operator.edits-only"}"#);
    let (status, _) = asked(&base, "/v2/creator-helper", own.reveal()).await;
    assert_eq!(status, 401, "no helper of an operator's");
    // Nor does anybody send in its name, or it in the creator's.
    for (from, name) in [(&mut agent, actor), (&mut ws, Actor::Creator(maker.1))] {
        from.send(intent(name, 9, wire::VERB, None)).await.unwrap();
        assert_eq!(refusal(from).await, "intent-not-granted");
    }
}

/// What is signed in ends within [`AGAIN`] of the role's end, and of a directory that cannot say twice running; the creator's
/// token and socket stay.
#[tokio::test(flavor = "multi_thread")]
async fn an_operators_sign_in_ends_with_the_role_or_when_nobody_can_say() {
    let site = Site::open();
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    let (gw, base) = site.gateway(maker.1, Tokens::default()).await;
    let page = token(&base, "test:Maker").await;
    let (_page, outcome) = sign_in(&base, &page).await;
    assert_eq!(outcome, resume::STARTED);
    for unreachable in [false, true] {
        site.give(&ada);
        let computer = site.connect("Ada");
        let own = [token(&base, &computer).await, token(&base, &computer).await];
        let (mut ws, outcome) = sign_in(&base, &own[0]).await;
        assert_eq!(outcome, resume::STARTED);
        assert_eq!(gw.tokens.read().unwrap().stored().count(), 3);
        if unreachable {
            site.store.set_reachable(false);
            let (status, said) = asked(&base, creator::PATH, &computer).await;
            assert_eq!(status, 503, "{said}");
            assert!(word(&said, "detail").contains("nothing was allowed"));
        } else {
            site.take(&ada);
            let (status, said) = asked(&base, creator::PATH, &computer).await;
            assert_eq!((status, word(&said, "refused")), (403, "not-an-operator"));
        }
        let ended = async {
            while gw.tokens.read().unwrap().stored().count() > 1 {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        let ended = tokio::time::timeout(AGAIN * 2, ended).await;
        assert!(ended.is_ok(), "unreachable {unreachable}: it goes on");
        // The socket it left open does nothing more: it is told so and closed.
        let edit = replica::edit::wire::VERB;
        let id = replica::operator::of_principal(ada.1).unwrap();
        ws.send(intent(Actor::Creator(id), 1, edit, None))
            .await
            .unwrap();
        let told = map(&mut ws).await;
        let refused = Value::Text(Name::new(REFUSED).unwrap());
        assert!(told.values().any(|v| *v == refused), "{told:?}");
        while let Some(m) = next(&mut ws).await {
            assert!(matches!(m, Message::Close(_)), "{m:?}");
        }
        for t in &own {
            assert_eq!(sign_in(&base, t).await.1, REFUSED);
        }
        let left = gw.tokens.read().unwrap().stored().count();
        assert_eq!(left, 1, "the creator's own is left");
        assert_eq!(sign_in(&base, &page).await.1, resume::STARTED);
    }
}

/// A file taken away can't be brought back, and the world's log has nothing of it: the gateway's says who did it.
#[tokio::test(flavor = "multi_thread")]
async fn the_log_says_who_removed_a_file() {
    let dir = std::env::temp_dir().join(format!("operator-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("held")).unwrap();
    let hash = |n: u8| format!("1220{}", format!("{n:02x}").repeat(32));
    for n in [1, 2] {
        std::fs::write(dir.join("held").join(hash(n)), b"a file").unwrap();
    }
    let site = Site::open();
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    site.give(&ada);
    let (gw, base) = site.gateway(maker.1, Tokens::default()).await;
    let _ = gw
        .uploads
        .set(Uploads::open(&dir, std::env::current_exe().unwrap(), false).unwrap());
    let id = replica::operator::of_principal(ada.1).unwrap();
    for (n, session, who, actor) in [
        (1, "test:Maker".to_owned(), "the creator", maker.1),
        (2, site.connect("Ada"), "an operator of the site", id),
    ] {
        let token = token(&base, &session).await;
        let (at, path) = (base.clone(), format!("/v2/uploads/{}", hash(n)));
        let removed = move || http(&at, "DELETE", &path, Some(token.reveal()), "");
        let (status, said) = tokio::task::spawn_blocking(removed).await.unwrap();
        assert_eq!(status, 200, "{said}");
        let grant = Grant::Actor(Actor::Creator(actor)).to_text();
        let line = format!("upload {} (held) removed by {who} ({grant})", hash(n));
        let log = site.log.lock().unwrap();
        assert!(log.iter().any(|l| l.contains(&line)), "{line}: {log:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An operator's id is one no account and no helper can reach by counting: both ways are refused by name.
#[test]
fn an_operators_id_is_never_a_creators_or_a_helpers() {
    let scope = Scope([7; 16]);
    let principal = Id::new(scope, 3).unwrap();
    let id = replica::operator::of_principal(principal).unwrap();
    assert_ne!(id, principal);
    assert!(replica::operator::of_principal(id).is_none());
    let helper = Id::new(scope, replica::operator::HELPERS + ((1 << 40) - 1)).unwrap();
    assert!(!replica::operator::is(helper));
    assert!(replica::operator::of_principal(helper).is_none());
    // Any client reads its grant as a creator's, with a counter like any other.
    let text = Grant::Actor(Actor::Creator(id)).to_text();
    assert_eq!(Grant::parse(&text), Some(Grant::Actor(Actor::Creator(id))));
}
