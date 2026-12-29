//! What a served world's recorded past needs of its creator's uploads (`replica::history::uploads`), from the world to
//! the gateway: the archiver notes the upload a definition names, the world writes it beside the uploads, and the
//! gateway does not remove the file when that definition is gone; also after the world has started again and the list
//! was lost, since every start makes it again.
use super::*;
use gatewayd::uploads::Uploads;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A gateway in this process that keeps uploads in `dir`, linked to the world's socket: its address and `creator`'s
/// token.
async fn keeping(socket: &Path, dir: &Path, creator: Actor) -> (String, Token) {
    let mut tokens = Tokens::default();
    let token = Token::issue(Grant::Actor(creator)).unwrap();
    tokens.add(Grant::Actor(creator), token.hash());
    let log: Log = Arc::new(|said: &str| println!("{said}"));
    let gw = Gateway::with_receipts(tokens, BUILD.to_vec(), log, Receipts::off());
    // No file is sent here, so its checker is never run: any program will do.
    let uploads = Uploads::open(dir, this_build().to_owned(), false).unwrap();
    assert!(gw.uploads.set(uploads).is_ok());
    tokio::spawn(world_link::run(gw.clone(), socket.to_owned()));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = tcp.local_addr().unwrap().to_string();
    tokio::spawn(axum::serve(tcp, socket::router(gw.clone())).into_future());
    let end = Instant::now() + Duration::from_secs(60);
    while !gw.link.up() {
        assert!(Instant::now() < end, "the gateway links to the world");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    (base, token)
}

/// The creator's request at `base`: its status and answer.
async fn asked(base: &str, token: &Token, method: &str, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(base).await.unwrap();
    let bearer = token.reveal();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nhost: {base}\r\nauthorization: Bearer {bearer}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
    );
    s.write_all(head.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    (head[9..12].parse().unwrap(), body.to_owned())
}

/// Waits until the list of uploads says each of `uses` of its hash.
async fn until(base: &str, token: &Token, uses: [(&String, &str); 2]) {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        let (status, list) = asked(base, token, "GET", "/v2/uploads").await;
        let is = |hash: &str, of: &str| {
            let row = list.split('}').find(|row| row.contains(hash));
            row.is_some_and(|row| row.ends_with(&format!("\"use\":\"{of}\"")))
        };
        if uses.iter().all(|(hash, of)| is(hash, of)) {
            return println!("{list}");
        }
        assert!(Instant::now() < end, "{uses:?}: {status} {list}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upload_a_gone_definition_named_is_kept_for_the_past_also_after_a_restart() {
    let d = scratch("past-up");
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed(&d, &facts, 1, (-40, 30));
    let bucket = d.join("bucket");
    let (id, creator) = creator(0xc8);
    record(&bucket, &w, id);
    let dir = w.dir.join("uploads");
    std::fs::create_dir_all(&dir).unwrap();
    let (statue, spare) = (
        format!("1220{}", "ab".repeat(32)),
        format!("1220{}", "cd".repeat(32)),
    );
    for hash in [&statue, &spare] {
        std::fs::write(dir.join(hash), b"glTF a model").unwrap();
    }
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (base, token) = keeping(&socket, &dir, creator).await;
    let mut ws = sign_in(&format!("ws://{base}{}", socket::PATH), &token).await;

    let entry = format!(
        r#"{{"format":"souls-entry/1","kind":"i2:statue","owner":"thing","geometry":{{"bounds_mm":[500,1500,500]}},"looks":{{"model":"upload:{statue}"}},"text":{{"card":"A statue."}}}}"#
    );
    let define = Op::Place {
        name: 1,
        kind: Name::new(&replica::kinds::defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            replica::kinds::defined::ENTRY,
            Value::Bytes(entry.into_bytes()),
        )]),
    };
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 1, 0, define)).await;
    assert_eq!(got.kind, 1, "the statue is defined: {got:?}");
    until(&base, &token, [(&statue, "now"), (&spare, "unused")]).await;
    let gone = Op::Remove {
        node: Ref::Node(got.names[&1]),
    };
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 2, got.version, gone)).await;
    assert_eq!(got.kind, 1, "its definition is taken away: {got:?}");

    let past = [(&statue, "past"), (&spare, "unused")];
    until(&base, &token, past).await;
    let at = format!("/v2/uploads/{statue}");
    let (status, said) = asked(&base, &token, "DELETE", &at).await;
    assert_eq!(status, 409, "{said}");
    assert!(said.contains("\"refused\":\"upload.in-past\""), "{said}");

    // The world starts again without its list: made again from what it recorded, no name is missing.
    drop(s);
    std::fs::remove_file(w.dir.join("uploads.past")).unwrap();
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    until(&base, &token, past).await;
    let (status, said) = asked(&base, &token, "DELETE", &at).await;
    assert_eq!(status, 409, "{said}");
    let at = format!("/v2/uploads/{spare}");
    let (status, said) = asked(&base, &token, "DELETE", &at).await;
    assert_eq!(status, 200, "{said}");
    assert!(dir.join(&statue).is_file() && !dir.join(&spare).exists());
}
