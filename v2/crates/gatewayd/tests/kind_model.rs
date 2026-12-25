//! I2 (0.134): the gateway checks a kind's uploaded model. A real world (`worldd::answers`, I3's toggles world with a
//! creator) behind an in-process gateway keeping uploads. A creator's kind definition whose `looks.model` names an
//! upload the gateway does not hold as allowed is refused `kind.model-unknown` by the gateway, and the world's version
//! does not move (it never saw the edit); one naming an allowed upload is defined by the world. And what a creator may
//! remove: a file no kind of the world names, nor its recorded past, which the world tells beside the uploads
//! (`replica::history::uploads`; here the test writes it).

use std::collections::BTreeMap;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use gatewayd::receipts::Receipts;
use gatewayd::token::{Grant, Token, Tokens};
use gatewayd::uploads::{MODEL_UNKNOWN, Uploads};
use gatewayd::{Gateway, Log, resume, socket, world_link};
use replica::edit::wire::{VERB, parameters};
use replica::edit::{self, Op, Ref, Spot};
use replica::effects::{Actor, read_id};
use replica::encode::{Name, Value, decode, encode};
use replica::history::uploads::{beside, text};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Hello, Intent, PROTOCOL};
use replica::kinds::defined;
use replica::pose::{Quat, Support, Vec3};
use replica::world_model::Audience;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use worldd::answers::{self, Config};
use worldd::checkers::toggles;

mod pictures;
use pictures::png_of;

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const BUILD: [u8; 4] = [0x12, 0x20, 0xab, 0xcd];
const LINEAGE: Scope = Scope([0x6b; 16]);

fn actor(scope: u8, kind: fn(Id) -> Actor) -> Actor {
    kind(Id::new(Scope([scope; 16]), 1).unwrap())
}

fn basis(sequence: u64) -> Value {
    Version {
        lineage: LINEAGE,
        zone: Id::new(LINEAGE, 0).unwrap(),
        epoch: 1,
        sequence,
    }
    .to_value()
}

/// An edit intent: `ops` from `actor` under `sequence`, planned against version `planned`.
fn edit_intent(actor: Actor, sequence: u64, planned: u64, ops: &[Op]) -> Vec<u8> {
    edit_intent_until(actor, sequence, planned, ops, i64::MAX)
}

/// [`edit_intent`] that the world takes until `expiry` (unix µs).
fn edit_intent_until(
    actor: Actor,
    sequence: u64,
    planned: u64,
    ops: &[Op],
    expiry: i64,
) -> Vec<u8> {
    let i = Intent {
        actor,
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: parameters(ops),
        sequence,
        basis: basis(planned),
        expiry,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    encode(&i.to_value()).unwrap()
}

fn spot(x: i64) -> Spot {
    Spot {
        slot: None,
        position: Vec3::new(x, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::None,
    }
}

/// An answer as the client reads it: kind (1 receipt, 2 refusal), reason, the failing operation, names, and the
/// version the world stood at.
#[derive(Debug)]
#[allow(dead_code)]
struct Got {
    kind: u64,
    reason: String,
    op: Option<u64>,
    names: BTreeMap<u64, Id>,
    version: u64,
}

fn read_answer(v: &Value) -> Got {
    let Value::Map(f) = v else { panic!("a frame") };
    let version = match f.get(&1) {
        Some(Value::Array(a)) => match a.get(3) {
            Some(Value::Uint(s)) => *s,
            _ => panic!("a version"),
        },
        _ => panic!("a version"),
    };
    let Some(Value::Map(a)) = f.get(&2) else {
        panic!("an answer")
    };
    let uint = |k| match a.get(&k) {
        Some(Value::Uint(n)) => Some(*n),
        _ => None,
    };
    Got {
        kind: uint(3).unwrap(),
        reason: match a.get(&4) {
            Some(Value::Text(t)) => t.as_str().to_owned(),
            _ => String::new(),
        },
        op: uint(7),
        names: match a.get(&6) {
            Some(Value::Map(m)) => m.iter().map(|(n, id)| (*n, read_id(id).unwrap())).collect(),
            _ => BTreeMap::new(),
        },
        version,
    }
}

async fn next(ws: &mut Ws) -> Value {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("an answer within 10 s")
            .expect("the socket is open")
            .expect("a message");
        if let Message::Binary(b) = m {
            return decode(&b).unwrap().value;
        }
    }
}

async fn put(ws: &mut Ws, bytes: Vec<u8>) {
    ws.send(Message::Binary(bytes.into())).await.unwrap();
}

/// Connects, exchanges first frames and signs in; the stream must start.
async fn connect(url: &str, token: &Token) -> Ws {
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL,
        build: BUILD.to_vec(),
        refused: None,
        other: None,
    };
    put(&mut ws, hello.to_bytes().unwrap()).await;
    next(&mut ws).await;
    let sign_in = BTreeMap::from([(1, Value::Text(Name::new(token.reveal()).unwrap()))]);
    put(&mut ws, encode(&Value::Map(sign_in)).unwrap()).await;
    let Value::Map(o) = next(&mut ws).await else {
        panic!("an outcome")
    };
    assert_eq!(
        o.get(&4),
        Some(&Value::Text(Name::new(resume::STARTED).unwrap()))
    );
    ws
}

async fn send(ws: &mut Ws, bytes: Vec<u8>) -> Got {
    put(ws, bytes).await;
    let got = read_answer(&next(ws).await);
    println!("{got:?}");
    got
}

/// The `assets-check` program the gateway's uploads are opened with: `ASSETS_CHECK`, else this build's (no upload is
/// checked here; the store is only opened).
fn checker() -> PathBuf {
    if let Ok(p) = std::env::var("ASSETS_CHECK") {
        return p.into();
    }
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().parent().unwrap().to_owned();
    let program = dir.join("assets-check");
    if !program.is_file() {
        let mut cmd = std::process::Command::new(env!("CARGO"));
        cmd.args(["build", "-p", "assets", "--bin", "assets-check"]);
        if dir.file_name().is_some_and(|n| n == "release") {
            cmd.arg("--release");
        }
        assert!(cmd.status().unwrap().success(), "assets-check builds");
    }
    program
}

/// A world with a creator behind a gateway keeping uploads in `dir`, and the creator's socket and the world's root.
async fn world(tag: &str, dir: &std::path::Path) -> (Ws, Actor, Id) {
    let (ws, creator, root, ..) = world_with(tag, dir, |u| u).await;
    (ws, creator, root)
}

/// [`world`], its uploads passed through `with` first; with the gateway's address and the creator's token.
async fn world_with(
    tag: &str,
    dir: &std::path::Path,
    with: impl FnOnce(Uploads) -> Uploads,
) -> (Ws, Actor, Id, String, Token) {
    world_rooms(tag, dir, 1, with).await
}

/// [`world_with`] with `rooms` rooms at the root.
async fn world_rooms(
    tag: &str,
    dir: &std::path::Path,
    rooms: usize,
    with: impl FnOnce(Uploads) -> Uploads,
) -> (Ws, Actor, Id, String, Token) {
    let built = toggles::World::build(rooms, 0, 0);
    let root = built
        .replica
        .tree()
        .node(built.replica.tree().root())
        .unwrap()
        .id();
    let creator = actor(0xc0, Actor::Creator);
    let Actor::Creator(creator_id) = creator else {
        unreachable!()
    };
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.measures = false;
    cfg.tick = Duration::from_millis(10);
    cfg.edits = Some(edit::World {
        creator: creator_id,
        kinds: toggles::kinds(),
    });
    let world = answers::start(
        built.replica,
        toggles::rules(),
        sim::log::Mem::default(),
        cfg,
    )
    .unwrap();
    let path = std::env::temp_dir().join(format!("gw-i2-{tag}-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap();
    let door = world.door();
    std::thread::spawn(move || {
        let _world = world;
        for stream in listener.incoming().flatten() {
            let d = door.clone();
            std::thread::spawn(move || answers::serve(d, stream));
        }
    });
    let mut tokens = Tokens::default();
    let ct = Token::issue(Grant::Actor(creator)).unwrap();
    tokens.add(Grant::Actor(creator), ct.hash());
    let log: Log = std::sync::Arc::new(|_: &str| {});
    let gw = Gateway::with_receipts(tokens, BUILD.to_vec(), log, Receipts::off());
    let _ = gw
        .uploads
        .set(with(Uploads::open(dir, checker(), false).unwrap()));
    tokio::spawn(world_link::run(gw.clone(), path));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = tcp.local_addr().unwrap().to_string();
    let url = format!("ws://{base}{}", socket::PATH);
    tokio::spawn(axum::serve(tcp, socket::router(gw.clone())).into_future());
    while !gw.link.up() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    (connect(&url, &ct).await, creator, root, base, ct)
}

/// One HTTP request to the gateway at `base` with the creator's bearer `token`: the status and the body.
async fn http(base: &str, method: &str, path: &str, token: &Token, body: &[u8]) -> (u16, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = TcpStream::connect(base).await.unwrap();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nhost: {base}\r\nauthorization: Bearer {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        token.reveal(),
        body.len()
    );
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(body).await.unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.unwrap();
    let text = String::from_utf8_lossy(&out).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head[9..12].parse().unwrap(), body.to_owned())
}

/// A kind definition at the root, as the creator's client places one (`define`): its entry names `model`.
fn define(root: Id, model: &str) -> Op {
    let entry = format!(
        r#"{{"format":"souls-entry/1","kind":"i2:statue","owner":"thing","geometry":{{"bounds_mm":[500,1500,500]}},"looks":{{"model":"{model}"}},"text":{{"card":"A statue."}}}}"#
    );
    Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(root),
        at: spot(0),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(entry.into_bytes()))]),
    }
}

fn uploads_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gatewayd-i2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The world tells which uploads its recorded past needs, whole up to `to`.
fn past_needs(dir: &std::path::Path, to: i64, hashes: &[&String]) {
    let names = hashes.iter().map(|h| (*h).clone()).collect();
    std::fs::write(beside(dir), text(to, &names)).unwrap();
}

/// The folder of a finished test, and what the world told beside it.
fn cleared(dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_file(beside(dir));
}

#[tokio::test(flavor = "multi_thread")]
async fn i2_a_kind_naming_an_upload_the_gateway_does_not_hold_as_allowed_is_refused_before_the_world()
 {
    let dir = uploads_dir("refused");
    let held = format!("1220{}", "ab".repeat(32));
    std::fs::create_dir_all(dir.join("held")).unwrap();
    std::fs::write(dir.join("held").join(&held), b"held for review").unwrap();
    let (mut c, creator, root) = world("refused", &dir).await;
    for (sequence, model) in [
        (1, format!("upload:1220{}", "0".repeat(64))),
        (2, format!("upload:{held}")),
        (3, "upload:not-a-hash".to_owned()),
    ] {
        put(
            &mut c,
            edit_intent(creator, sequence, 0, &[define(root, &model)]),
        )
        .await;
        let Value::Map(f) = next(&mut c).await else {
            panic!("an answer")
        };
        // the gateway's own refusal: before the world sent any version it is `{2: answer}`, else at the world's version
        let answer = f.get(&2).expect("an answer");
        let Value::Map(a) = answer else {
            panic!("an answer map")
        };
        assert_eq!(a.get(&3), Some(&Value::Uint(2)), "a refusal for {model}");
        assert_eq!(
            a.get(&4),
            Some(&Value::Text(Name::new(MODEL_UNKNOWN).unwrap())),
            "{model}"
        );
        if let Some(v) = f.get(&1) {
            let Value::Array(v) = v else {
                panic!("a version")
            };
            assert_eq!(
                v.get(3),
                Some(&Value::Uint(0)),
                "the world's version did not move: it never saw {model}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn i2_a_kind_naming_an_allowed_upload_passes_and_the_world_defines_it() {
    let dir = uploads_dir("allowed");
    let allowed = format!("1220{}", "cd".repeat(32));
    std::fs::write(dir.join(&allowed), b"glTF an allowed model").unwrap();
    let (mut c, creator, root) = world("allowed", &dir).await;
    let got = send(
        &mut c,
        edit_intent(creator, 1, 0, &[define(root, &format!("upload:{allowed}"))]),
    )
    .await;
    assert_eq!((got.kind, got.reason.as_str()), (1, ""), "defined: {got:?}");
    assert!(got.version > 0, "the world committed it: {got:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #7165: with more than `replica::tree::CHUNK` things at the world's root, its child list is chunked; the gateway
/// still finds the kind naming an upload among them (it reads through the chunk records), so removing that upload is
/// refused `upload.in-use`.
#[tokio::test(flavor = "multi_thread")]
async fn an_upload_named_by_a_kind_among_many_root_things_is_kept() {
    let dir = uploads_dir("chunked-root");
    let used = format!("1220{}", "cd".repeat(32));
    std::fs::write(dir.join(&used), b"glTF the statue's model").unwrap();
    let rooms = replica::tree::CHUNK + 6;
    let (mut c, creator, root, base, token) = world_rooms("chunked-root", &dir, rooms, |u| u).await;
    let got = send(
        &mut c,
        edit_intent(creator, 1, 0, &[define(root, &format!("upload:{used}"))]),
    )
    .await;
    assert_eq!(got.kind, 1, "the statue is defined: {got:?}");
    let (status, kept) = http(&base, "DELETE", &format!("/v2/uploads/{used}"), &token, b"").await;
    println!("removing the statue's model among {rooms} rooms: {status} {kept}");
    assert_eq!(status, 409, "{kept}");
    assert!(
        kept.contains("\"refused\":\"upload.in-use\"") && kept.contains("i2:statue@"),
        "{kept}"
    );
    assert!(dir.join(&used).is_file(), "kept");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #6471 A2: the creator lists the world's uploads; removing one a kind of the world names (read from the world's own
/// definitions) is refused `upload.in-use`, naming the kind; removing the other is taken and frees its share of the
/// quota: an upload the quota refused before the removal passes the quota after it.
#[tokio::test(flavor = "multi_thread")]
async fn a6471_a2_a_used_upload_is_kept_and_an_unused_one_is_removed_freeing_the_quota() {
    let dir = uploads_dir("a6471");
    let (used, spare) = (
        format!("1220{}", "cd".repeat(32)),
        format!("1220{}", "ef".repeat(32)),
    );
    std::fs::write(dir.join(&used), b"glTF the statue's model").unwrap();
    std::fs::write(dir.join(&spare), b"glTF a model nobody uses").unwrap();
    let two = assets::store::WorldLimits {
        count: 2,
        bytes: 200_000_000,
    };
    let (mut c, creator, root, base, token) =
        world_with("a6471", &dir, |u| u.with_limits(two)).await;
    let got = send(
        &mut c,
        edit_intent(creator, 1, 0, &[define(root, &format!("upload:{used}"))]),
    )
    .await;
    assert_eq!(got.kind, 1, "the statue is defined: {got:?}");
    let (status, list) = http(&base, "GET", "/v2/uploads", &token, b"").await;
    println!("the list: {list}");
    assert_eq!(status, 200, "{list}");
    for h in [&used, &spare] {
        assert!(
            list.contains(&format!("{{\"hash\":\"{h}\",\"format\":\"glb\",")),
            "{h}: {list}"
        );
    }
    assert!(
        list.contains("\"files\":2,") && list.contains("\"most_files\":2,"),
        "{list}"
    );
    // Full: an upload is refused by the quota before its check.
    let (status, full) = http(
        &base,
        "POST",
        gatewayd::uploads::PATH,
        &token,
        b"not a model",
    )
    .await;
    assert_eq!(status, 422, "{full}");
    assert!(full.contains("\"refused\":\"upload.quota\""), "{full}");
    let (status, kept) = http(&base, "DELETE", &format!("/v2/uploads/{used}"), &token, b"").await;
    println!("removing the statue's model: {status} {kept}");
    assert_eq!(status, 409, "{kept}");
    assert!(
        kept.contains("\"refused\":\"upload.in-use\"") && kept.contains("i2:statue@"),
        "{kept}"
    );
    assert!(dir.join(&used).is_file(), "kept");
    past_needs(&dir, i64::MAX, &[&used]);
    let (status, removed) = http(
        &base,
        "DELETE",
        &format!("/v2/uploads/{spare}"),
        &token,
        b"",
    )
    .await;
    println!("removing the spare: {status} {removed}");
    assert_eq!(status, 200, "{removed}");
    assert!(
        removed.contains("\"files\":1,") && removed.contains("caches"),
        "{removed}"
    );
    assert!(!dir.join(&spare).exists(), "removed");
    // The quota is free again: the same body now reaches the check, which refuses it for what it is.
    let (status, checked) = http(
        &base,
        "POST",
        gatewayd::uploads::PATH,
        &token,
        b"not a model",
    )
    .await;
    println!("after the removal: {status} {checked}");
    assert!(
        !checked.contains("upload.quota"),
        "the quota no longer refuses: {checked}"
    );
    cleared(&dir);
}

/// #6471 (the read): an edit naming an upload that passed the gateway may still reach the world, so the upload is not
/// removed until that edit's expiry (and the slack) has passed, though the world refused it and names nothing.
// An intent's expiry is real time (T5), as the gateway reads it.
#[allow(clippy::disallowed_methods)]
#[tokio::test(flavor = "multi_thread")]
async fn a6471_an_upload_an_edit_named_is_not_removed_before_that_edit_s_expiry() {
    let dir = uploads_dir("a6471-named");
    let pending = format!("1220{}", "ab".repeat(32));
    std::fs::write(dir.join(&pending), b"glTF a model on its way").unwrap();
    let (mut c, creator, _, base, token) = world_with("a6471-named", &dir, |u| u).await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_micros() as i64;
    // How long this test's own edit lasts, no limit of the gateway's: 5 s, so that a slow hosted machine still delivers
    // it in time. One that comes after its expiry keeps the file for an hour, and the last removal here would fail.
    let left = 5_000_000;
    // Under a parent the world does not hold: it passes the gateway, and the world refuses it.
    let nowhere = Id::new(Scope([0x77; 16]), 9).unwrap();
    let got = send(
        &mut c,
        edit_intent_until(
            creator,
            1,
            0,
            &[define(nowhere, &format!("upload:{pending}"))],
            now + left,
        ),
    )
    .await;
    assert_ne!(got.kind, 1, "refused by the world: {got:?}");
    let at = format!("/v2/uploads/{pending}");
    let (status, early) = http(&base, "DELETE", &at, &token, b"").await;
    println!("removing it at once: {status} {early}");
    assert_eq!(status, 503, "{early}");
    assert!(
        early.contains("\"refused\":\"upload.unchecked\"")
            && early.contains("may still reach the world"),
        "{early}"
    );
    assert!(dir.join(&pending).is_file(), "kept");
    let lapse = left + gatewayd::uploads::NAMED_SLACK_US + 300_000;
    tokio::time::sleep(Duration::from_micros(lapse as u64)).await;
    // What the world told of its past before that edit could no longer reach it says nothing of this upload yet.
    past_needs(&dir, now + left, &[]);
    let (status, early) = http(&base, "DELETE", &at, &token, b"").await;
    println!("its past told up to then only: {status} {early}");
    assert_eq!(status, 503, "{early}");
    assert!(
        early.contains("\"refused\":\"upload.unchecked\"") && early.contains("recorded past"),
        "{early}"
    );
    past_needs(&dir, now + lapse, &[]);
    let (status, later) = http(&base, "DELETE", &at, &token, b"").await;
    println!("after its expiry: {status} {later}");
    assert_eq!(status, 200, "{later}");
    assert!(!dir.join(&pending).exists(), "removed");
    cleared(&dir);
}

/// A file no kind names now, but the recorded past does, is listed so and removed only when the creator says that
/// replays may lose it; while the world has not said what its past needs, no file is unused, and none is removed.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_only_the_past_needs_is_kept_unless_the_creator_says_it_may_be_lost() {
    let dir = uploads_dir("past");
    let hashes = ["ab", "cd", "ef"].map(|pair| format!("1220{}", pair.repeat(32)));
    let [now, past, spare] = &hashes;
    for h in &hashes {
        std::fs::write(dir.join(h), b"glTF a model").unwrap();
    }
    let (mut c, creator, root, base, token) = world_with("past", &dir, |u| u).await;
    let model = format!("upload:{now}");
    let got = send(&mut c, edit_intent(creator, 1, 0, &[define(root, &model)])).await;
    assert_eq!(got.kind, 1, "defined: {got:?}");
    let list = async || http(&base, "GET", "/v2/uploads", &token, b"").await.1;
    let remove = async |h: &str, body: &[u8]| {
        let (status, said) = http(&base, "DELETE", &format!("/v2/uploads/{h}"), &token, body).await;
        println!("removing {h}: {status} {said}");
        (status, said)
    };
    let row = |h: &str, of: &str| {
        format!(
            "{{\"hash\":\"{h}\",\"format\":\"glb\",\"bytes\":12,\"state\":\"allowed\",\"use\":\"{of}\"}}"
        )
    };

    // The world has said nothing of its past yet, or not to the end.
    let half = text(i64::MAX, &[past.clone()].into());
    for told in [None, Some(&half[..half.len() - 1])] {
        if let Some(told) = told {
            std::fs::write(beside(&dir), told).unwrap();
        }
        let said = list().await;
        for (h, of) in [(now, "now"), (past, "unknown"), (spare, "unknown")] {
            assert!(said.contains(&row(h, of)), "{h} {of}: {said}");
        }
        assert!(said.contains("\"files\":3,"), "{said}");
        for h in [past, spare] {
            let (status, said) = remove(h, b"").await;
            assert_eq!(status, 503, "{said}");
            assert!(said.contains("\"upload.unchecked\""), "{said}");
        }
    }

    past_needs(&dir, i64::MAX, &[now, past]);
    let said = list().await;
    println!("the list: {said}");
    for (h, of) in [(now, "now"), (past, "past"), (spare, "unused")] {
        assert!(said.contains(&row(h, of)), "{h} {of}: {said}");
    }
    let figures = "\"files\":2,\"bytes\":24,\"most_files\":200,\"most_bytes\":200000000,\
                   \"past_files\":1,\"past_bytes\":12,\"most_past_bytes\":200000000}";
    assert!(said.ends_with(figures), "{said}");
    for body in ["", "anyway", "{\"anyway\":false}", "{\"anyway\":[true]}"] {
        let (status, said) = remove(past, body.as_bytes()).await;
        assert_eq!(status, 409, "{body}: {said}");
        assert!(said.contains("\"refused\":\"upload.in-past\""), "{said}");
    }
    assert!(dir.join(past).is_file(), "kept");
    // What a kind names now is not lost for any word.
    let anyway = b"{\"anyway\": true}";
    let (status, said) = remove(now, anyway).await;
    assert_eq!(status, 409, "{said}");
    assert!(said.contains("\"refused\":\"upload.in-use\""), "{said}");
    let (status, said) = remove(spare, b"").await;
    assert_eq!(status, 200, "{said}");
    assert!(!said.contains("\"past\":"), "{said}");
    let (status, said) = remove(past, anyway).await;
    assert_eq!(status, 200, "{said}");
    assert!(
        said.contains("\"past\":\"lost\"") && said.contains("\"past_files\":0,"),
        "{said}"
    );
    let left: Vec<bool> = hashes.iter().map(|h| dir.join(h).exists()).collect();
    assert_eq!(left, [true, false, false]);
    cleared(&dir);
}

/// A picture may hang by its address in a frame, now or in the recorded past, in words the gateway does not look through:
/// it is never listed as unused, and goes only when the creator says so.
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_never_called_unused_and_goes_only_when_the_creator_says_so() {
    let dir = uploads_dir("pictures");
    let (picture, model) = (
        format!("1220{}", "ab".repeat(32)),
        format!("1220{}", "cd".repeat(32)),
    );
    std::fs::write(dir.join(&picture), b"\x89PNG a picture").unwrap();
    std::fs::write(dir.join(&model), b"glTF a model").unwrap();
    let (_c, _, _, base, token) = world_with("pictures", &dir, |u| u).await;
    past_needs(&dir, i64::MAX, &[]);
    let (_, list) = http(&base, "GET", "/v2/uploads", &token, b"").await;
    println!("the list: {list}");
    for (h, of) in [(&picture, "maybe"), (&model, "unused")] {
        let row = list.split('}').find(|row| row.contains(h.as_str()));
        let of = format!("\"use\":\"{of}\"");
        assert!(row.is_some_and(|row| row.ends_with(&of)), "{of}: {list}");
    }
    let at = format!("/v2/uploads/{picture}");
    let (status, said) = http(&base, "DELETE", &at, &token, b"").await;
    assert_eq!(status, 409, "{said}");
    assert!(
        said.contains("\"refused\":\"upload.maybe-used\""),
        "{said}"
    );
    assert!(dir.join(&picture).is_file(), "kept");
    let (status, said) = http(&base, "DELETE", &at, &token, b"{\"anyway\":true}").await;
    assert_eq!(status, 200, "{said}");
    assert!(!dir.join(&picture).exists(), "removed");
    cleared(&dir);
}

/// What only the past needs takes no room of the world's number of files; and one of those that was cleared before
/// comes back by sending the same bytes again, under the same name, though the world is full.
#[tokio::test(flavor = "multi_thread")]
async fn files_only_the_past_needs_take_no_room_and_a_lost_one_comes_back() {
    let dir = uploads_dir("past-room");
    let two = assets::store::WorldLimits {
        count: 2,
        bytes: 200_000_000,
    };
    let (_c, _, _, base, token) = world_with("past-room", &dir, |u| u.with_limits(two)).await;
    let post = async |fill: u8| {
        let file = png_of("taken off by the check", fill);
        let (status, said) = http(&base, "POST", gatewayd::uploads::PATH, &token, &file).await;
        println!("picture {fill}: {status} {said}");
        (status, said)
    };
    let hash_of = |said: &str| said["{\"hash\":\"".len()..][..68].to_owned();
    let (status, said) = post(1).await;
    assert_eq!(status, 200, "{said}");
    let old = hash_of(&said);
    let kept = std::fs::read(dir.join(&old)).unwrap();
    assert_eq!(post(2).await.0, 200);
    let (status, said) = post(3).await;
    assert_eq!(
        status, 422,
        "every file counts until the past is known: {said}"
    );

    past_needs(&dir, i64::MAX, &[&old]);
    assert_eq!(post(3).await.0, 200, "the first is only the past's");
    let (status, said) = post(4).await;
    assert_eq!(status, 422, "{said}");
    assert!(
        said.contains("\"refused\":\"upload.quota\"") && said.contains("\"files\":2,"),
        "{said}"
    );

    // As in a world cleared before it knew: the past still names a file that is gone.
    std::fs::remove_file(dir.join(&old)).unwrap();
    let (_c, _, _, base, token) = world_with("past-again", &dir, |u| u.with_limits(two)).await;
    let post = async |fill: u8| {
        let file = png_of("taken off by the check", fill);
        http(&base, "POST", gatewayd::uploads::PATH, &token, &file).await
    };
    let (status, said) = post(4).await;
    assert_eq!(status, 422, "another file is still one too many: {said}");
    assert!(said.contains("\"refused\":\"upload.quota\""), "{said}");
    let (status, said) = post(1).await;
    assert_eq!((status, hash_of(&said)), (200, old.clone()), "{said}");
    assert_eq!(std::fs::read(dir.join(&old)).unwrap(), kept);
    let (_, list) = http(&base, "GET", "/v2/uploads", &token, b"").await;
    assert!(
        list.contains("\"files\":2,") && list.contains("\"past_files\":1,"),
        "{list}"
    );
    cleared(&dir);
}
