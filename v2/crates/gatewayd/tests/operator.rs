//! An operator of the site at a world's gateway (`gatewayd::operator`), with the real directory: only an account with the
//! role gets a token, and only of the site that gave it; the token edits and handles the world's files, and nothing
//! else; no line of the tokens file makes one; and what is signed in ends when the role does, while the creator's
//! stays. What the world does with an operator's edits is `worldd/tests/edit_served/operator.rs`.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use directoryd::accounts::{operators, principal_from_text, serve, store::Store as Accounts};
use directoryd::directory::Directory;
use directoryd::directory::store::{Memory, Store};
use directoryd::worlds::list::Worlds;
use futures_util::{SinkExt, StreamExt};
use gatewayd::creator::{self, Exchange};
use gatewayd::operator::AGAIN;
use gatewayd::receipts::Receipts;
use gatewayd::token::{Grant, REFUSED, Token, Tokens};
use gatewayd::{Gateway, Log, resume, socket};
use replica::effects::Actor;
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Hello, Intent, PROTOCOL};
use tokio_tungstenite::tungstenite::Message;

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const BUILD: [u8; 4] = [0x12, 0x20, 0xab, 0xcd];

fn post(at: &str, path: &str, bearer: Option<&str>, body: &str) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(at).unwrap();
    let auth = bearer.map_or(String::new(), |b| format!("authorization: Bearer {b}\r\n"));
    let length = body.len();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nhost: {at}\r\n{auth}content-length: {length}\r\nconnection: close\r\n\r\n{body}"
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
            pairing: None,
            log: std::sync::Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                Directory::new(shared, Name::new("m1").unwrap()),
                Default::default(),
                Box::new(|_| Ok(())),
            )),
        };
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || serve::run(l, Arc::new(app)));
        Site { store, at }
    }

    fn person(&self, name: &str) -> Person {
        let asked = format!("{{\"name\":\"{name}\"}}");
        let (status, said) = post(&self.at, "/v1/account/test-sign-in", None, &asked);
        assert_eq!(status, 200, "{said}");
        let principal = principal_from_text(word(&said, "principal")).unwrap();
        (word(&said, "account").to_owned(), principal)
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
        let log: Log = Arc::new(|_: &str| {});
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

fn intent(actor: Actor, sequence: u64, verb: &str, body: Option<Id>) -> Message {
    let i = Intent {
        actor,
        verb: Name::new(verb).unwrap(),
        target: None,
        parameters: BTreeMap::new(),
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
    let (status, said) = asked(&there, creator::PATH, "operator:test:Ada").await;
    assert_eq!((status, word(&said, "refused")), (403, "not-an-operator"));
    // Nor is an operator's request one without the word, nor a session nobody signed in with.
    for (session, status, name) in [
        ("test:Ada", 403, "not-the-creator"),
        ("operator:", 401, "session-refused"),
        ("operator:nobody", 401, "session-refused"),
        ("operator:test:not/a/name", 401, "session-refused"),
    ] {
        let (got, said) = asked(&base, creator::PATH, session).await;
        assert_eq!((got, word(&said, "refused")), (status, name), "{session}");
    }

    let own = token(&base, "operator:test:Ada").await;
    let (mut ws, outcome) = sign_in(&base, &own).await;
    assert_eq!(outcome, resume::STARTED);
    // An operator's sign-in takes nothing from the creator's agent, nor the agent's from it.
    let (mut agent, outcome) = sign_in(&base, &agents).await;
    assert_eq!(outcome, resume::STARTED);
    // It drives no body, does no act, reads no message, and makes no helper.
    let actor = Actor::Creator(id);
    ws.send(intent(actor, 1, "souls:walk", Some(maker.1)))
        .await
        .unwrap();
    assert_eq!(refusal(&mut ws).await, gatewayd::operator::EDITS_ONLY);
    ws.send(intent(actor, 2, "life:wave", None)).await.unwrap();
    assert_eq!(refusal(&mut ws).await, gatewayd::operator::EDITS_ONLY);
    let edit = replica::edit::wire::VERB;
    ws.send(intent(actor, 3, edit, Some(maker.1)))
        .await
        .unwrap();
    assert_eq!(refusal(&mut ws).await, gatewayd::operator::EDITS_ONLY);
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
        from.send(intent(name, 9, edit, None)).await.unwrap();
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
        let own = [
            token(&base, "operator:test:Ada").await,
            token(&base, "operator:test:Ada").await,
        ];
        let (mut ws, outcome) = sign_in(&base, &own[0]).await;
        assert_eq!(outcome, resume::STARTED);
        assert_eq!(gw.tokens.read().unwrap().stored().count(), 3);
        if unreachable {
            site.store.set_reachable(false);
            let (status, said) = asked(&base, creator::PATH, "operator:test:Ada").await;
            assert_eq!(status, 503, "{said}");
            assert!(word(&said, "detail").contains("nothing was allowed"));
        } else {
            site.take(&ada);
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
