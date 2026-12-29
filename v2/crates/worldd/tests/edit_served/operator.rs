//! An operator of the site at a served world ([`replica::operator`]): the real directory's word, the real gateway's
//! exchange and `worldd serve`, all on one folder store. The operator edits beside the world's creator, each under its
//! own name; it changes, is told and is synced nothing of what is in a closed container; the rule that nobody is buried
//! binds it; and its edits end the moment the role is taken, or cannot be read, while the creator's go on.

use super::*;
use directoryd::accounts::{
    b64url, operators, principal_from_text, random, serve as accounts_served,
};
use directoryd::directory::{Directory, folder::Folder};
use gatewayd::creator::{self as creators, Exchange};
use replica::edit::kept::{Edit, State};
use replica::operator as of_site;

/// The site's directory, on the store in `bucket`: the test sign-in, the operators and the worlds' list.
struct Site {
    store: &'static (dyn Store + Send + Sync),
    at: String,
}

/// One `POST` to `at`: its status and its answer.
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

/// The first word under `key` in a JSON answer.
fn word(said: &str, key: &str) -> String {
    let rest = said.split_once(&format!("\"{key}\":\"")).map(|(_, r)| r);
    rest.and_then(|r| r.split_once('"'))
        .unwrap_or_else(|| panic!("{key} in {said}"))
        .0
        .to_owned()
}

impl Site {
    fn open(bucket: &Path) -> Site {
        std::fs::create_dir_all(bucket).unwrap();
        let store: &'static (dyn Store + Send + Sync) =
            Box::leak(Box::new(Folder::new(bucket.to_owned())));
        let app = accounts_served::App {
            store: directoryd::accounts::store::Store::open(Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: true,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(
                directoryd::pairing::Pairing::open(
                    Path::new(":memory:"),
                    None,
                    "https://example.invalid",
                )
                .unwrap(),
            ),
            log: std::sync::Mutex::new(Box::new(std::io::sink())),
            worlds: Some(directoryd::worlds::list::Worlds::new(
                Directory::new(store, Name::new("m1").unwrap()),
                Default::default(),
                Box::new(|_| Ok(())),
            )),
        };
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || accounts_served::run(l, Arc::new(app)));
        Site { store, at }
    }

    /// The test person `name`, signed in once: its account and principal.
    fn person(&self, name: &str) -> (String, Id) {
        let asked = format!("{{\"name\": \"{name}\"}}");
        let (status, said) = post(&self.at, "/v1/account/test-sign-in", None, &asked);
        assert_eq!(status, 200, "{said}");
        let principal = principal_from_text(&word(&said, "principal")).unwrap();
        (word(&said, "account"), principal)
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

    /// What the operations command does ([`operators::command`]).
    fn give(&self, (account, principal): &(String, Id)) {
        operators::give(&self.store, account, *principal, "the test", 1)
            .unwrap()
            .expect("given");
    }

    fn take(&self, (account, _): &(String, Id)) {
        operators::take(&self.store, account, "the test", 2)
            .unwrap()
            .expect("taken");
    }
}

/// A gateway whose tokens come from the exchange alone: its socket's address and its host.
async fn exchanging(socket: &Path, site: &Site, creator: Id) -> (String, String) {
    let log: Log = Arc::new(|_: &str| {});
    let gw = Gateway::with_receipts(Tokens::default(), BUILD.to_vec(), log, Receipts::off());
    let _ = gw.exchange.set(Exchange {
        authority_required: false,
        creator,
        directory: site.at.clone(),
    });
    tokio::spawn(world_link::run(gw.clone(), socket.to_owned()));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = tcp.local_addr().unwrap().to_string();
    tokio::spawn(axum::serve(tcp, socket::router(gw.clone())).into_future());
    let end = Instant::now() + Duration::from_secs(60);
    while !gw.link.up() {
        assert!(Instant::now() < end, "the gateway links to the world");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    (format!("ws://{base}{}", socket::PATH), base)
}

/// The gateway's answer to `session`'s request for a token.
async fn exchanged(base: &str, session: &str) -> (u16, String) {
    let (base, session) = (base.to_owned(), session.to_owned());
    tokio::task::spawn_blocking(move || post(&base, creators::PATH, Some(&session), ""))
        .await
        .unwrap()
}

async fn signed(url: &str, base: &str, session: &str) -> Ws {
    let (status, said) = exchanged(base, session).await;
    assert_eq!(status, 200, "{said}");
    sign_in(url, &Token::parse(&word(&said, "token")).unwrap()).await
}

/// One sync request `n` on `ws`, and its answer.
async fn asks(ws: &mut Ws, n: u64, field: u64, list: Vec<Value>) -> BTreeMap<u64, Value> {
    use replica::sync::wire::ASK;
    let m = BTreeMap::from([(ASK, Value::Uint(n)), (field, Value::Array(list))]);
    put(ws, encode(&Value::Map(m)).unwrap()).await;
    loop {
        if let Value::Map(a) = next(ws).await
            && a.get(&ASK) == Some(&Value::Uint(n))
        {
            return a;
        }
    }
}

/// Every node a whole sync on `ws` holds.
async fn synced(ws: &mut Ws) -> std::collections::BTreeSet<Id> {
    use replica::sync::{self, Copy, wire};
    let mut copy = Copy::default();
    let a = asks(ws, 1, wire::IDS, Vec::new()).await;
    let (ids, hashes) = sync::read_hashes(&a).expect("hashes");
    let mut d = copy.compare(&ids, hashes);
    for n in 2.. {
        let asked = copy.ask(&mut d, wire::RECORDS_MOST);
        if asked.is_empty() {
            break;
        }
        let hs = asked.iter().cloned().map(Value::Bytes).collect();
        let a = asks(ws, n, wire::RECORDS, hs).await;
        copy.take(&mut d, &asked, sync::read_records(&a).expect("records"))
            .expect("the records match their hashes");
    }
    copy.finish(d).expect("the sync finishes");
    let reached = copy.reach().expect("the copy's records");
    let mut out = std::collections::BTreeSet::new();
    for h in &reached {
        let Some(Ok(record)) = copy.record(h).map(decode) else {
            continue;
        };
        if let Value::Map(m) = record.value
            && let Some(id) = m.get(&1).and_then(|v| replica::effects::read_id(v).ok())
        {
            out.insert(id);
        }
    }
    out
}

/// The kept edits as `ws` is told them.
async fn kept(ws: &mut Ws, asked: Vec<u8>) -> Vec<Edit> {
    put(ws, asked).await;
    let v = next(ws).await;
    let Value::Map(f) = &v else { panic!("a frame") };
    let Some(Value::Map(a)) = f.get(&2) else {
        panic!("an answer")
    };
    let Some(Value::Array(edits)) = a.get(&4) else {
        panic!("the kept edits, not {a:?}")
    };
    edits.iter().map(|e| Edit::read(e).unwrap()).collect()
}

/// The creator is `Maker`; `Ada` is somebody the site gives the role.
#[tokio::test(flavor = "multi_thread")]
async fn an_operator_edits_beside_the_creator_each_named_and_what_is_closed_stays_closed() {
    let d = scratch("operator");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for (folder, file) in [("storage", "chest.json"), ("food", "coffee_mug.json")] {
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        std::fs::copy(kinds.join(folder).join(file), entries.join(file)).unwrap();
    }
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&entries));
    let bucket = d.join("bucket");
    let site = Site::open(&bucket);
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    record(&bucket, &w, maker.1);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (url, base) = exchanging(&socket, &site, maker.1).await;
    let creator = Actor::Creator(maker.1);
    let id = of_site::of_principal(ada.1).unwrap();
    let operator = Actor::Creator(id);

    // Without the role: refused in words. With it, a token under an id of its own.
    site.give(&ada);
    let computer = site.connect("Ada");
    site.take(&ada);
    let (status, said) = exchanged(&base, &computer).await;
    assert_eq!(
        (status, word(&said, "refused").as_str()),
        (403, "not-an-operator")
    );
    assert_eq!(
        word(&said, "detail"),
        "this account is no operator of this site"
    );
    site.give(&ada);
    let computer = site.connect("Ada");
    let (status, said) = exchanged(&base, &computer).await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(word(&said, "as"), "operator");
    assert_eq!(word(&said, "grant"), Grant::Actor(operator).to_text());
    // The role makes nobody the creator: Ada's ordinary sign-in is refused as before.
    let (status, said) = exchanged(&base, "test:Ada").await;
    assert_eq!(
        (status, word(&said, "refused").as_str()),
        (403, "not-the-creator")
    );

    let mut theirs = signed(&url, &base, "test:Maker").await;
    let mut ops = signed(&url, &base, &computer).await;
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (chest, mug) = (pinned("eden:chest"), pinned("eden:coffee_mug"));
    let inside = *rules.kinds[chest.as_str()].slots.keys().next().unwrap();
    let place = |kind: &Name, parent: Id, at: Spot| Op::Place {
        name: 1,
        kind: kind.clone(),
        parent: Ref::Node(parent),
        at,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let ground = |x: i64| Spot {
        slot: None,
        position: Vec3::new(x, 0, 30 * M),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: w.ground,
            height: 0,
        },
    };
    let slot = Spot {
        slot: Some(inside),
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let op = place(&chest, w.ground, ground(-30 * M));
    let (got, _) = send(&mut theirs, edit_intent(&w, creator, 1, 0, op)).await;
    assert_eq!(got.kind, 1, "the creator's chest: {got:?}");
    let chest = got.names[&1];
    let op = place(&mug, chest, slot);
    let (got, _) = send(&mut theirs, edit_intent(&w, creator, 2, got.version, op)).await;
    assert_eq!(got.kind, 1, "a mug in the chest: {got:?}");
    let hidden = got.names[&1];
    // Each writes under a sequence of its own.
    let op = place(&mug, w.ground, ground(-26 * M));
    let (got, _) = send(&mut ops, edit_intent(&w, operator, 1, got.version, op)).await;
    assert_eq!(got.kind, 1, "the operator's mug: {got:?}");
    let open = got.names[&1];

    // Whose each edit was. The operator is told that there is one in the chest, and nothing of it.
    let at = got.version;
    let asked = |a, sequence| asked_intent(&w, a, sequence, at, &Asked::Kept(None));
    let told = kept(&mut theirs, asked(creator, 3)).await;
    let by: Vec<_> = told.iter().map(|e| e.by).collect();
    assert_eq!(by, [Some(id), Some(maker.1), Some(maker.1)]);
    assert_eq!(told[1].things[0].node, hidden);
    let ops_told = kept(&mut ops, asked(operator, 2)).await;
    assert_eq!(ops_told.iter().map(|e| e.by).collect::<Vec<_>>(), by);
    assert_eq!((ops_told[1].things.len(), ops_told[1].more), (0, 1));
    assert_eq!(ops_told[2].things[0].node, chest);

    // The operator's copy of the world is a stranger's; the creator's is whole.
    let (whole, strangers) = (synced(&mut theirs).await, synced(&mut ops).await);
    for (n, what) in [(chest, "the chest"), (open, "the operator's mug")] {
        assert!(whole.contains(&n) && strangers.contains(&n), "{what}");
    }
    assert!(whole.contains(&hidden), "the creator holds the hidden mug");
    assert!(!strangers.contains(&hidden), "the operator does not");

    // The creator's undo with no name takes back the creator's own newest edit, the operator's its own.
    for (ws, actor, n) in [(&mut theirs, creator, 4), (&mut ops, operator, 3)] {
        for asked in [Asked::Undo, Asked::Redo] {
            let n = n + u64::from(asked == Asked::Redo);
            let (got, _) = send(ws, asked_intent(&w, actor, n, at, &asked)).await;
            assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{got:?}");
        }
    }
    let told = kept(&mut theirs, asked(creator, 6)).await;
    let turned: Vec<_> = told.iter().map(|e| (e.by, e.turned_by)).collect();
    let (its, whose) = (Some(id), Some(maker.1));
    assert_eq!(turned, [(its, its), (whose, whose), (whose, None)]);

    // The creator undoes the operator's edit by name, and is told whose it was and who took it back.
    let undo = asked_intent(&w, creator, 7, at, &Asked::UndoOf(told[0].first));
    let (undone, _) = send(&mut theirs, undo).await;
    assert_eq!(undone.kind, 1, "{undone:?}");
    assert_eq!(
        undone.detail,
        "an operator of this site made that edit, less than a minute before"
    );
    let told = kept(&mut theirs, asked(creator, 8)).await;
    let theirs_undone = told.iter().find(|e| e.by == Some(id)).expect("still kept");
    assert_eq!(
        (theirs_undone.state, theirs_undone.turned_by),
        (State::Undone, Some(maker.1))
    );

    // Nobody is buried by an operator either. A Soul stands once it has acted (C3).
    let mut souls = connect_socket(&socket);
    souls
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let (sx, sz) = (-37 * M, 30 * M);
    walk(&mut souls, &w, w.souls[0], 1, sx, sz);
    assert_eq!(socket_end(&mut souls).kind, 1, "the Soul's walk ends");
    let op = wall(&w, sx, sz);
    let (got, _) = send(&mut ops, edit_intent(&w, operator, 5, undone.version, op)).await;
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-bury"));

    // The role taken: the very next edit is refused, in words, whatever token is still held. The creator edits on.
    let away = |x: i64| wall(&w, x, 30 * M);
    site.take(&ada);
    let op = away(-20 * M);
    let (got, _) = send(&mut ops, edit_intent(&w, operator, 6, got.version, op)).await;
    assert_eq!((got.kind, got.reason.as_str()), (2, "not-an-operator"));
    assert!(got.detail.contains("nothing was changed"), "{got:?}");
    let op = away(-20 * M);
    let (got, _) = send(&mut theirs, edit_intent(&w, creator, 9, got.version, op)).await;
    assert_eq!(got.kind, 1, "the creator's wall: {got:?}");
    let (status, _) = exchanged(&base, &computer).await;
    assert_eq!(status, 403);

    // The store out of reach (a file where its folder was): never allowed because unknown, and said so.
    site.give(&ada);
    let computer = site.connect("Ada");
    let mut ops = signed(&url, &base, &computer).await;
    std::fs::rename(&bucket, d.join("bucket.away")).unwrap();
    std::fs::write(&bucket, b"").unwrap();
    let op = away(-16 * M);
    let (got, _) = send(&mut ops, edit_intent(&w, operator, 7, got.version, op)).await;
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "operator.not-confirmed")
    );
    assert!(got.detail.contains("could not be read"), "{got:?}");
    let (status, said) = exchanged(&base, &computer).await;
    assert_eq!(status, 503, "{said}");
    assert!(word(&said, "detail").contains("nothing was allowed"));
}

/// A safe whose number is its creator's alone.
const SAFE: &str = r#"{ "format": "souls-entry/1", "kind": "yard:safe", "owner": "thing", "motion": { "how": "fixed" },
  "state": { "number": { "n": 28, "type": "int", "unit": "count", "default": 0, "audience": { "rule": "creator" } } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [600, 900, 600] }, "text": { "name": "safe" },
  "forms": { "turn": { "who": "anyone", "starts": "act", "needs": [],
    "steps": [{ "step": "walk_to", "point": "front" }],
    "effects": [{ "change": "set", "field": "number", "to": 5, "event": "turned" }] } } }"#;

/// The creator put a mug in a chest, and a Soul hides in a wardrobe. An operator is told that somebody or something is
/// in its way and not what; it gets for the mug's id what an id that never was gets; it puts nothing in, undoes and
/// redoes nothing there, and sets no claims. The chest whole it takes away and brings back. The creator does and is told all
/// of it.
#[tokio::test(flavor = "multi_thread")]
async fn an_operator_neither_changes_nor_learns_what_is_in_a_closed_container() {
    use replica::edit::claims::F_CLAIMS;
    use replica::who_may::F_ACCESS;
    use replica::world_model::show;
    let d = scratch("operator-closed");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for (folder, file) in [
        ("storage", "chest.json"),
        ("storage", "wardrobe.json"),
        ("food", "coffee_mug.json"),
    ] {
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        std::fs::copy(kinds.join(folder).join(file), entries.join(file)).unwrap();
    }
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&entries));
    let bucket = d.join("bucket");
    let site = Site::open(&bucket);
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    record(&bucket, &w, maker.1);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (url, base) = exchanging(&socket, &site, maker.1).await;
    site.give(&ada);
    let mut theirs = signed(&url, &base, "test:Maker").await;
    let mut ops = signed(&url, &base, &site.connect("Ada")).await;
    let creator = Actor::Creator(maker.1);
    let operator = Actor::Creator(of_site::of_principal(ada.1).unwrap());

    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (chest, mug) = (pinned("eden:chest"), pinned("eden:coffee_mug"));
    let slot = Spot {
        slot: Some(*rules.kinds[chest.as_str()].slots.keys().next().unwrap()),
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let ground = |x: i64| Spot {
        slot: None,
        position: Vec3::new(x * M, 0, 24 * M),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: w.ground,
            height: 0,
        },
    };
    let place = |kind: &Name, parent: Id, at: Spot| Op::Place {
        name: 1,
        kind: kind.clone(),
        parent: Ref::Node(parent),
        at,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let remove = |id: Id| Op::Remove {
        node: Ref::Node(id),
    };
    let set = |id: Id, field: u64, to: Value| Op::Set {
        node: Ref::Node(id),
        field,
        to,
    };
    let latest = || served_copy(&w).0.version();
    // Each asks under a sequence of its own.
    let sequences = [std::cell::Cell::new(0), std::cell::Cell::new(0)];
    let count = |a: Actor| {
        let of = &sequences[usize::from(a == operator)];
        of.set(of.get() + 1);
        of.get()
    };
    let edited = |op: Op| Asked::Batch(vec![op], None);
    let ask = |a: Actor, planned: u64, asked: Asked| asked_intent(&w, a, count(a), planned, &asked);

    let op = edited(place(&chest, w.ground, ground(-20)));
    let (got, _) = send(&mut theirs, ask(creator, 0, op)).await;
    assert_eq!(got.kind, 1, "the chest: {got:?}");
    let the_chest = got.names[&1];
    let op = edited(place(&pinned("eden:wardrobe"), w.ground, ground(-30)));
    let (got, _) = send(&mut theirs, ask(creator, got.version, op)).await;
    assert_eq!(got.kind, 1, "the wardrobe: {got:?}");
    let wardrobe = got.names[&1];
    let op = edited(place(&mug, the_chest, slot));
    let (got, _) = send(&mut theirs, ask(creator, got.version, op)).await;
    assert_eq!(got.kind, 1, "the mug in the chest: {got:?}");
    let hidden = got.names[&1];

    // Who hides in the wardrobe, asked for by a check alone, which writes nothing.
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-30 * M, 0, 26 * M));
    assert_eq!(socket_end(&mut hand.s).kind, 1, "it walks there");
    for verb in ["eden:open", "eden:hide_in"] {
        let got = hand.act(verb, wardrobe, BTreeMap::new());
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
    }
    let hider = show(body_of(&w, w.souls[0]));
    let checked = |actor: Actor| {
        let parameters = parameters(&[remove(wardrobe)]);
        let i = Intent {
            actor,
            verb: Name::new(VERB).unwrap(),
            target: None,
            parameters: replica::edit::wire::with_check(parameters, true),
            sequence: count(actor),
            basis: basis(w.root.scope(), latest()),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        encode(&i.to_value()).unwrap()
    };
    let (told, _) = send(&mut theirs, checked(creator)).await;
    let (kept_from, _) = send(&mut ops, checked(operator)).await;
    for got in [&told, &kept_from] {
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.in-use"));
    }
    assert!(
        told.detail.contains(&format!("Soul {hider} is in ")),
        "{told:?}"
    );
    assert_eq!(
        kept_from.detail,
        told.detail
            .replace(&format!("Soul {hider}"), "somebody you cannot see"),
        "somebody, and not who"
    );

    // #11555: so does the refusal of any other edit of the wardrobe while it is in there.
    let slots = || set(wardrobe, sim::ground::scene::F_SLOTS, Value::Array(vec![]));
    let (told, _) = send(&mut theirs, ask(creator, latest(), edited(slots()))).await;
    let (kept_from, _) = send(&mut ops, ask(operator, latest(), edited(slots()))).await;
    println!("#11555: {} | {}", told.detail, kept_from.detail);
    for got in [&told, &kept_from] {
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.in-use"));
    }
    assert!(told.detail.contains(&format!("Soul {hider} ")), "{told:?}");
    assert!(!kept_from.detail.contains(&hider), "{kept_from:?}");
    assert!(kept_from.detail.contains("somebody"), "{kept_from:?}");

    // #11555: what a try says of a field that is the creator's alone: an operator is told it as if it had never been set.
    let own = Name::new(&replica::kinds::defined::kind().0).unwrap();
    let mut op = place(
        &own,
        w.root,
        Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
    );
    if let Op::Place { fields, .. } = &mut op {
        fields.insert(
            replica::kinds::defined::ENTRY,
            Value::Bytes(SAFE.as_bytes().to_vec()),
        );
    }
    let (got, _) = send(&mut theirs, ask(creator, latest(), edited(op))).await;
    assert_eq!(got.kind, 1, "a kind of its own: {got:?}");
    let safe = replica::kinds::defined::read(SAFE.as_bytes(), &|_| false)
        .unwrap()
        .full;
    let op = place(&Name::new(&safe).unwrap(), w.ground, ground(-10));
    let (got, _) = send(&mut theirs, ask(creator, latest(), edited(op))).await;
    assert_eq!(got.kind, 1, "one of it: {got:?}");
    let safe = got.names[&1];
    let op = edited(set(safe, 28, Value::Uint(7)));
    let (got, _) = send(&mut theirs, ask(creator, latest(), op)).await;
    assert_eq!(got.kind, 1, "its number: {got:?}");
    let turn = Intent {
        actor: Actor::Soul(w.souls[0]),
        verb: Name::new("yard:turn").unwrap(),
        target: Some(Target::Node(safe)),
        parameters: BTreeMap::new(),
        sequence: 1,
        basis: basis(w.root.scope(), 0),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let turn = || Asked::Try(vec![encode(&turn.to_value()).unwrap()], 1);
    put(&mut theirs, ask(creator, latest(), turn())).await;
    let told = next(&mut theirs).await;
    put(&mut ops, ask(operator, latest(), turn())).await;
    let kept_from = next(&mut ops).await;
    for (told, knows) in [(told, true), (kept_from, false)] {
        let (rows, _) = super::tryout::rows(&told);
        let is = |c: &&json::Value| c.get("field").and_then(json::Value::str) == Some("number");
        let set = rows[0].changes.iter().find(is).expect("it was turned");
        assert_eq!(set.get("to"), Some(&json::Value::Int(5)));
        assert_eq!(
            set.get("from") == Some(&json::Value::Int(7)),
            knows,
            "{set:?}"
        );
    }

    // The mug by its id: word for word what an id that never was gets, whatever is asked of it.
    let never = Id::new(hidden.scope(), 1 << 40).unwrap();
    let asked = |id: Id| {
        [
            remove(id),
            set(id, F_ACCESS, Value::Uint(1)),
            Op::Move {
                node: Ref::Node(id),
                at: slot,
            },
            place(&mug, id, slot),
        ]
    };
    for (of_it, of_none) in asked(hidden).into_iter().zip(asked(never)) {
        let what = format!("{of_it:?}");
        let (got, _) = send(&mut ops, ask(operator, latest(), edited(of_it))).await;
        let (none, _) = send(&mut ops, ask(operator, latest(), edited(of_none))).await;
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.node-missing"));
        assert_eq!(got.reason, none.reason, "{what}");
        assert_eq!(got.detail, none.detail.replace(&show(never), &show(hidden)));
    }
    // Nothing goes in beside it, nothing is kept to somebody, and the claims are the creator's.
    let mut kept_to_one = place(&mug, w.ground, ground(-16));
    if let Op::Place { audience, .. } = &mut kept_to_one {
        *audience = Audience::Of(w.souls[0]);
    }
    let claims = |to: Vec<Value>| set(w.root, F_CLAIMS, Value::Array(to));
    for (op, name) in [
        (place(&mug, the_chest, slot), "operator.not-in-the-open"),
        (kept_to_one, "operator.not-in-the-open"),
        (claims(Vec::new()), "operator.claims"),
    ] {
        let (got, _) = send(&mut ops, ask(operator, latest(), edited(op))).await;
        assert_eq!((got.kind, got.reason.as_str()), (2, name), "{got:?}");
        assert!(got.detail.contains("nothing was changed"), "{got:?}");
    }

    // By an edit's number: neither an undo nor a redo of what the creator did in there, nor of its claims.
    let row = vec![
        Value::Text(Name::new("c:part").unwrap()),
        Value::Text(Name::new("part:one").unwrap()),
        int(200_000),
        int(200_000),
        int(210_000),
        int(210_000),
    ];
    let op = edited(claims(vec![Value::Array(row)]));
    let (got, _) = send(&mut theirs, ask(creator, latest(), op)).await;
    assert_eq!(got.kind, 1, "the creator's claim: {got:?}");
    for (of, name) in [
        (hidden, "operator.not-in-the-open"),
        (w.root, "operator.claims"),
    ] {
        for undo in [true, false] {
            // Turned, an edit has another number.
            let list = kept(&mut theirs, ask(creator, latest(), Asked::Kept(None))).await;
            let named = |e: &&Edit| e.things.iter().any(|t| t.node == of);
            let first = list.iter().find(named).expect("kept").first;
            let turn = match undo {
                true => Asked::UndoOf(first),
                false => Asked::RedoOf(first),
            };
            let bytes = ask(operator, latest(), turn.clone());
            let (got, _) = send(&mut ops, bytes).await;
            assert_eq!(
                (got.kind, got.reason.as_str()),
                (2, name),
                "{turn:?}: {got:?}"
            );
            let (got, _) = send(&mut theirs, ask(creator, latest(), turn)).await;
            assert_eq!(got.kind, 1, "the creator's own: {got:?}");
        }
    }
    let there = |id: Id| served_copy(&w).0.tree().handle(id).is_some();
    assert!(there(hidden));
    let of_operator = |p: &replica::effects::Part| {
        let by = |e: &replica::effects::Effect| e.envelope.actor == operator;
        p.effects.iter().any(by)
    };
    assert!(!logged(&w).iter().any(of_operator), "it changed nothing");

    // An older plan names what changed since, to the creator alone.
    let before = latest();
    let op = edited(set(hidden, F_ACCESS, Value::Uint(2)));
    let (got, _) = send(&mut theirs, ask(creator, before, op)).await;
    assert_eq!(got.kind, 1, "the creator's mark on the mug: {got:?}");
    let away = || edited(remove(the_chest));
    let (told, _) = send(&mut theirs, ask(creator, before, away())).await;
    let (kept_from, _) = send(&mut ops, ask(operator, before, away())).await;
    for (got, named) in [(told, true), (kept_from, false)] {
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.stale"));
        assert_eq!(got.detail.contains(&show(hidden)), named, "{got:?}");
    }

    // The chest is in the open: away with all it holds, and back with it.
    let (got, _) = send(&mut ops, ask(operator, latest(), away())).await;
    assert_eq!(got.kind, 1, "the chest away: {got:?}");
    assert!(!there(the_chest) && !there(hidden));
    let (got, _) = send(&mut ops, ask(operator, latest(), Asked::Undo)).await;
    assert_eq!(got.kind, 1, "and back: {got:?}");
    assert!(there(the_chest) && there(hidden));
    // A copy asked for at once may be of the world just before.
    let end = Instant::now() + Duration::from_secs(30);
    let strangers = loop {
        let copy = synced(&mut ops).await;
        if copy.contains(&the_chest) {
            break copy;
        }
        assert!(Instant::now() < end, "the chest is in its copy again");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert!(!strangers.contains(&hidden));
}

/// An operator lets nobody into what is closed or kept, by none of the ways an edit has: not by a link that makes its own
/// Soul one of those who see in, nor by the row that a link writes, a lock, a mark or a borrowed entry, nor by an undo or
/// a redo of what the creator did so. The creator does all of it, and an operator ties a thing to a thing.
#[tokio::test(flavor = "multi_thread")]
async fn an_operator_lets_nobody_in_by_a_link_a_lock_or_a_mark() {
    use replica::edit::claims::F_CLAIMS;
    use replica::who_may::{F_ACCESS, F_OWNER};
    const NOTES: u64 = 30;
    const LOCKED: u64 = 29;
    const OPEN: u64 = 60;
    let d = scratch("operator-ways");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for (folder, file) in [
        ("storage", "chest.json"),
        ("signup", "sheet.json"),
        ("food", "coffee_mug.json"),
        ("places", "cottage.json"),
    ] {
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        std::fs::copy(kinds.join(folder).join(file), entries.join(file)).unwrap();
    }
    // A sheet whose notes are in the field where a link names itself on its door: no operation says that it writes there.
    let sheet = std::fs::read_to_string(entries.join("sheet.json")).unwrap();
    let odd = sheet
        .replace("\"eden:signup_sheet\"", "\"eden:odd_sheet\"")
        .replace(
            "\"n\": 30, \"type\": \"list\"",
            "\"n\": 7, \"type\": \"list\"",
        );
    assert!(odd.contains("\"n\": 7, "), "{odd}");
    std::fs::write(entries.join("odd_sheet.json"), odd).unwrap();
    // A cottage that holds its floor, as the kinds of a world's own buildings do.
    let cottage = std::fs::read_to_string(entries.join("cottage.json")).unwrap();
    let floors = r#"{"children": {"floor": {"kind": "eden:floor", "most": 4}},"#;
    let floored = cottage.trim_start().replacen('{', floors, 1);
    std::fs::write(entries.join("cottage.json"), floored).unwrap();
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&entries));
    let bucket = d.join("bucket");
    let site = Site::open(&bucket);
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    record(&bucket, &w, maker.1);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (url, base) = exchanging(&socket, &site, maker.1).await;
    site.give(&ada);
    let mut theirs = signed(&url, &base, "test:Maker").await;
    let mut ops = signed(&url, &base, &site.connect("Ada")).await;
    let creator = Actor::Creator(maker.1);
    let operator = Actor::Creator(of_site::of_principal(ada.1).unwrap());
    let sequences = [std::cell::Cell::new(0), std::cell::Cell::new(0)];
    let ask = |a: Actor, asked: &Asked| {
        let of = &sequences[usize::from(a == operator)];
        of.set(of.get() + 1);
        asked_intent(&w, a, of.get(), served_copy(&w).0.version(), asked)
    };
    // A body's own moves make an edit at it stale: it is asked again then.
    macro_rules! asks {
        ($ws:expr, $actor:expr, $asked:expr) => {
            loop {
                let (got, _) = send(&mut $ws, ask($actor, &$asked)).await;
                if got.reason != "edit.stale" {
                    break got;
                }
            }
        };
    }
    let name = |n: &str| Name::new(n).unwrap();
    let (_, rules) = served_copy(&w);
    let place = |plain: &str, x: i64| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        let op = Op::Place {
            name: 1,
            kind: name(rules.kinds.keys().find(full).expect("pinned")),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: Vec3::new(x * M, 0, 24 * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        Asked::Batch(vec![op], None)
    };
    let mut things = Vec::new();
    for (kind, x) in [
        ("eden:chest", -20),
        ("eden:signup_sheet", -24),
        ("eden:coffee_mug", -28),
        ("eden:coffee_mug", -30),
        ("eden:odd_sheet", -32),
    ] {
        let got = asks!(theirs, creator, place(kind, x));
        assert_eq!(got.kind, 1, "{kind}: {got:?}");
        things.push(got.names[&1]);
    }
    let (chest, sheet, mug, other, odd) = (things[0], things[1], things[2], things[3], things[4]);
    // The Soul the operator would let in is its own, for all the world knows. It has a body once it has acted.
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-20 * M, 0, 25 * M + M / 2));
    assert_eq!(socket_end(&mut hand.s).kind, 1, "it walks to the chest");
    let body = body_of(&w, w.souls[0]);
    let set = |id: Id, field: u64, to: Value| {
        let node = Ref::Node(id);
        Asked::Batch(vec![Op::Set { node, field, to }], None)
    };
    let row = || vec![Value::Uint(1)];
    let link = |ty: &str, ends: [Id; 2], row: Option<(u64, Vec<Value>)>| {
        let bare = row.is_none();
        let (field, row) = row.unwrap_or_default();
        let op = Op::Link {
            name: 1,
            ty: name(ty),
            ends: ends.map(Ref::Node),
            owner: replica::world_model::End::First,
            field,
            row,
            door: None,
            bare,
        };
        Asked::Batch(vec![op], None)
    };
    let mut on_a_door = link("eden:follows", [mug, other], Some((OPEN, row())));
    if let Asked::Batch(ops, _) = &mut on_a_door
        && let [Op::Link { door, .. }] = &mut ops[..]
    {
        *door = Some(Ref::Node(odd));
    }
    let looks_in = || link("eden:looker", [chest, body], None);
    let locks = |to: bool| set(chest, LOCKED, Value::Uint(to.into()));
    let claim = [
        Value::Text(name("c:part")),
        Value::Text(name("part:one")),
        int(200_000),
        int(200_000),
        int(210_000),
        int(210_000),
    ];
    let claims = set(
        w.root,
        F_CLAIMS,
        Value::Array(vec![Value::Array(claim.into())]),
    );
    let got = asks!(theirs, creator, claims);
    assert_eq!(got.kind, 1, "the creator's claim: {got:?}");

    let chest_as = |to: &str| set(chest, replica::tree::F_BORROWS, Value::Text(name(to)));
    let ways = [
        (
            "the claims, by a link's row",
            link("eden:follows", [w.root, mug], Some((F_CLAIMS, row()))),
            "operator.claims",
        ),
        (
            "a kept field, by a link's row",
            link("eden:follows", [sheet, mug], Some((NOTES, row()))),
            "operator.not-in-the-open",
        ),
        (
            "a kept field, by what a link writes on its door",
            on_a_door,
            "operator.not-in-the-open",
        ),
        ("a looker", looks_in(), "operator.not-in-the-open"),
        (
            "an organizer",
            link("eden:organizer", [sheet, w.souls[0]], None),
            "operator.not-in-the-open",
        ),
        (
            "a keeper",
            link("eden:keeper", [chest, body], None),
            "operator.rights",
        ),
        ("unlocked", locks(false), "operator.rights"),
        (
            "made public",
            set(chest, F_ACCESS, Value::Uint(1)),
            "operator.rights",
        ),
        (
            "given to nobody",
            set(chest, F_OWNER, Value::Uint(0)),
            "operator.rights",
        ),
        (
            "a keeper's body away",
            Asked::Batch(
                vec![Op::Remove {
                    node: Ref::Node(body),
                }],
                None,
            ),
            "operator.rights",
        ),
        (
            "another entry's",
            chest_as("eden:coffee_mug"),
            "operator.rights",
        ),
    ];
    for (what, asked, says) in ways {
        let got = asks!(ops, operator, asked);
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, says),
            "{what}: {got:?}"
        );
        assert!(got.detail.contains("nothing was changed"), "{got:?}");
    }

    // What the creator did so, by its number: neither taken back nor done again by an operator.
    // (A link that was taken back is done again for nobody.)
    for (what, does, says, turns) in [
        ("locked", locks(true), "operator.rights", &[true, false][..]),
        ("a looker", looks_in(), "operator.not-in-the-open", &[true]),
    ] {
        let got = asks!(theirs, creator, does);
        assert_eq!(got.kind, 1, "the creator's, {what}: {got:?}");
        for undo in turns.iter().copied() {
            // Turned, an edit has another number: the newest is the one just done.
            let list = kept(&mut theirs, ask(creator, &Asked::Kept(None))).await;
            let first = list.iter().map(|e| e.first).max().expect("kept");
            let turn = || match undo {
                true => Asked::UndoOf(first),
                false => Asked::RedoOf(first),
            };
            let got = asks!(ops, operator, turn());
            assert_eq!(
                (got.kind, got.reason.as_str()),
                (2, says),
                "{what}, {:?}: {got:?}",
                turn()
            );
            let got = asks!(theirs, creator, turn());
            assert_eq!(got.kind, 1, "the creator's own turn, {what}: {got:?}");
        }
    }
    let by_operator = || {
        let of = |e: &replica::effects::Effect| e.envelope.actor == operator;
        let parts = logged(&w);
        parts
            .iter()
            .flat_map(|p| &p.effects)
            .filter(|e| of(e))
            .count()
    };
    assert_eq!(by_operator(), 0, "it changed nothing");
    let live = replica::edit::claims::live(&served_copy(&w).0);
    assert_eq!(live.len(), 1, "the claim stands");

    // A thing tied to a thing is a builder's, and an operator's too.
    let got = asks!(ops, operator, link("eden:follows", [mug, other], None));
    assert_eq!(got.kind, 1, "one thing to another: {got:?}");
    assert_eq!(by_operator(), 1);

    // A Soul's body: what the creator did with one, no operator turns.
    macro_rules! refused {
        ($what:expr, $asked:expr) => {
            let got = asks!(ops, operator, $asked);
            let says = (got.kind, got.reason.as_str());
            assert_eq!(says, (2, "operator.rights"), "{}: {got:?}", $what);
        };
    }
    macro_rules! done {
        ($what:expr, $ws:expr, $actor:expr, $asked:expr) => {{
            let got = asks!($ws, $actor, $asked);
            assert_eq!(got.kind, 1, "{}: {got:?}", $what);
            got
        }};
    }
    macro_rules! newest {
        () => {{
            let list = kept(&mut theirs, ask(creator, &Asked::Kept(None))).await;
            list.iter().map(|e| e.first).max().expect("kept")
        }};
    }
    let spot = |slot: Option<u64>, (x, z): (i64, i64), support: Support| Spot {
        slot,
        position: Vec3::new(x * M, 0, z * M),
        orientation: Quat::IDENTITY,
        support,
    };
    let on_ground = |x: i64, z: i64| {
        let ground = Support::Surface {
            surface: w.ground,
            height: 0,
        };
        spot(None, (x, z), ground)
    };
    let one_op = |op: Op| Asked::Batch(vec![op], None);
    let node = Ref::Node(body);
    let at = on_ground(-22, 27);
    done!("moved", theirs, creator, one_op(Op::Move { node, at }));
    let moved = newest!();
    refused!("a body's move undone", Asked::UndoOf(moved));
    done!("removed", theirs, creator, one_op(Op::Remove { node }));
    let away = newest!();
    refused!("a body brought back", Asked::UndoOf(away));
    done!("brought back", theirs, creator, Asked::UndoOf(away));
    let back = newest!();
    refused!("a body away again", Asked::RedoOf(back));
    refused!("a mug to a body", link("eden:follows", [mug, body], None));
    let placed = |kind: &str, parent: Id, at: Spot, fields: BTreeMap<u64, Value>| {
        let pinned = |k: &&String| replica::world_model::plain(k) == kind;
        let full = rules.kinds.keys().find(pinned);
        one_op(Op::Place {
            name: 1,
            kind: name(full.map_or(kind, String::as_str)),
            parent: Ref::Node(parent),
            at,
            audience: Audience::Everyone,
            fields,
        })
    };
    let hand = spot(Some(1), (0, 0), Support::Slot);
    let into_it = placed("eden:coffee_mug", body, hand, BTreeMap::new());
    refused!("a mug into a hand", into_it);
    let chests = Value::Text(name("eden:chest"));
    let as_a_chest = set(other, replica::tree::F_BORROWS, chests);
    refused!("a chest's entry on a mug", as_a_chest);

    // A creator's kind has its lock where each revision has it, whoever defined the last.
    let define = |locked: u64| {
        use replica::kinds::defined;
        let record = format!(
            r#"{{"format":"souls-entry/1","kind":"garden:purse","owner":"thing","state":{{"locked":{{"n":{locked},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},"geometry":{{"bounds_mm":[200,200,200]}},"text":{{"name":"purse"}}}}"#
        );
        let d = defined::read(record.as_bytes(), &|_| false).expect("a record");
        let nowhere = spot(None, (0, 0), Support::None);
        let entry = BTreeMap::from([(defined::ENTRY, Value::Bytes(d.bytes.clone()))]);
        let kind = &defined::kind().0;
        (placed(kind, w.root, nowhere, entry), d.full.clone())
    };
    let (first, full) = define(29);
    done!("a purse defined", theirs, creator, first);
    let locked = BTreeMap::from([(29, Value::Uint(1))]);
    let purse = placed(&full, w.ground, on_ground(-36, 24), locked);
    let purse = done!("a purse", theirs, creator, purse).names[&1];
    refused!("unlocked", set(purse, 29, Value::Uint(0)));
    let elsewhere = define(35).0;
    done!("a purse defined anew", ops, operator, elsewhere);
    refused!("unlocked after it", set(purse, 29, Value::Uint(0)));

    // A building brings its parts, which the world adds to the edit: they are judged with it, and go with it.
    let whole = on_ground(60, 60);
    let cottage = placed("eden:cottage", w.ground, whole, BTreeMap::new());
    let house = done!("a building", ops, operator, cottage).names[&1];
    let parts = || {
        let copy = served_copy(&w).0;
        let tree = copy.tree();
        let (mut stack, mut kinds) = (Vec::from_iter(tree.handle(house)), Vec::new());
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or_default());
            kinds.extend(tree.node(h).map(|n| n.kind().as_str().to_owned()));
        }
        kinds
    };
    let of = |plain: &str| parts().iter().filter(|k| k.starts_with(plain)).count();
    let brought = (of("eden:floor@"), of("eden:room@"));
    assert_eq!(brought, (1, 3), "{:?}", parts());
    done!("a building away", ops, operator, Asked::Undo);
    assert!(parts().is_empty(), "with all of it: {:?}", parts());
}

/// A world with an operator's edits in its log goes back to an engine that knows no operators: the rollback's check lets
/// it, the older build itself starts in the state this one starts a copy in, takes the creator's edits and refuses the
/// operator's as any stranger's, and this build goes on from there with both.
///
/// `OLDER_WORLDD=$(v2/tools/older-worldd.sh <folder>) cargo test -p worldd --test edit_served goes_back_to_an_older --
/// --ignored --nocapture`, nightly on the worldd-nightly leg (`v2/tools/ci.sh`).
#[test]
#[ignore = "needs OLDER_WORLDD, a released build from before operators"]
fn a_world_with_an_operators_edits_goes_back_to_an_older_engine() {
    use supervisor::deploy::{as_kept, rollback_check, schemas};
    let older = PathBuf::from(std::env::var_os("OLDER_WORLDD").expect("OLDER_WORLDD"));
    let d = scratch("operator-back");
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_by(&older, &d, &facts, 1, (-40, 30), None);
    let bucket = d.join("bucket");
    let site = Site::open(&bucket);
    let (maker, ada) = (site.person("Maker"), site.person("Ada"));
    record(&bucket, &w, maker.1);
    site.give(&ada);
    let (creator, operator) = (
        Actor::Creator(maker.1),
        Actor::Creator(of_site::of_principal(ada.1).unwrap()),
    );
    let socket = d.join("s");
    let store = format!("folder:{}", bucket.display());
    let up = |by: &Path| {
        let s = serve_by(by, &w, &socket, Some(&store), &[], &[]);
        s.line("listening ", 60);
        let world = connect_socket(&socket);
        let wait = Some(Duration::from_secs(60));
        world.set_read_timeout(wait).unwrap();
        (s, world)
    };
    let (mut sequence, mut planned) = (0, 0);
    // The creator's is asked again until the world has read who that is.
    let mut ask = |world: &mut UnixStream, actor: Actor, asked: Asked| {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            sequence += 1;
            let bytes = asked_intent(&w, actor, sequence, planned, &asked);
            let length = u32::try_from(bytes.len()).unwrap();
            world.write_all(&length.to_be_bytes()).unwrap();
            world.write_all(&bytes).unwrap();
            let got = socket_answer(world);
            planned = planned.max(got.version);
            let unread = ["edit.creator-not-read-yet", "edit.not-the-creator"];
            let again = got.reason == "edit.stale"
                || actor == creator && unread.contains(&got.reason.as_str());
            if !again || Instant::now() > end {
                return got;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let done = |got: Got| assert_eq!(got.kind, 1, "{got:?}");
    let lay = |x: i64| Asked::Batch(vec![wall(&w, x * M, 30 * M)], None);

    let (s, mut world) = up(this_build());
    done(ask(&mut world, creator, lay(-30)));
    done(ask(&mut world, operator, lay(-26)));
    done(ask(&mut world, operator, Asked::Undo));
    done(ask(&mut world, operator, Asked::Redo));
    drop((s, world));

    let (this, old) = (schemas(this_build()).unwrap(), schemas(&older).unwrap());
    let said = rollback_check(&old, &as_kept(this, &old, &w.dir), true);
    assert_eq!(said, Ok(()), "it may go back");
    let twin = |by: &Path, name: &str| {
        let dir = d.join(name);
        let copied = Command::new("cp").arg("-R").arg(&w.dir).arg(&dir).status();
        assert!(copied.expect("cp").success());
        let (souls, wall) = (w.souls.clone(), w.wall.clone());
        let twin = Seeded {
            dir,
            souls,
            wall,
            ..w
        };
        let s = serve_by(by, &twin, &d.join(format!("{name}.s")), None, &[], &[]);
        s.line("worldd: started at tick", 60)
    };
    let (here, there) = (twin(this_build(), "a"), twin(&older, "b"));
    println!("this build: {here}\nthe older: {there}");
    assert_eq!(here, there, "the same world on both");

    let (s, mut world) = up(&older);
    done(ask(&mut world, creator, lay(-22)));
    let got = ask(&mut world, operator, lay(-18));
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "edit.not-the-creator"),
        "an engine that knows no operators lets none in"
    );
    done(ask(&mut world, creator, Asked::Undo));
    drop((s, world));

    let (_s, mut world) = up(this_build());
    done(ask(&mut world, creator, lay(-22)));
    done(ask(&mut world, operator, lay(-18)));
    let _ = std::fs::remove_dir_all(&d);
}
