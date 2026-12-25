//! An operator of the site at a served world ([`replica::operator`]): the real directory's word, the real gateway's
//! exchange and `worldd serve`, all on one folder store. The operator edits beside the world's creator, each under its
//! own name; it is told and synced nothing of what is in a closed container; the rule that nobody is buried binds it; and
//! its edits end the moment the role is taken, or cannot be read, while the creator's go on.

use super::*;
use directoryd::accounts::{operators, principal_from_text, serve as accounts_served};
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

/// The word under `key` in a flat JSON answer.
fn word(said: &str, key: &str) -> String {
    let v = json::parse(said).unwrap_or_else(|e| panic!("{e:?}: {said}"));
    let found = v.get(key).and_then(json::Value::str);
    found
        .unwrap_or_else(|| panic!("{key} in {said}"))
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
            pairing: None,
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
    let (status, said) = exchanged(&base, "operator:test:Ada").await;
    assert_eq!(
        (status, word(&said, "refused").as_str()),
        (403, "not-an-operator")
    );
    assert_eq!(
        word(&said, "detail"),
        "this account is no operator of this site"
    );
    site.give(&ada);
    let (status, said) = exchanged(&base, "operator:test:Ada").await;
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
    let mut ops = signed(&url, &base, "operator:test:Ada").await;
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
    let (status, _) = exchanged(&base, "operator:test:Ada").await;
    assert_eq!(status, 403);

    // The store out of reach (a file where its folder was): never allowed because unknown, and said so.
    site.give(&ada);
    let mut ops = signed(&url, &base, "operator:test:Ada").await;
    std::fs::rename(&bucket, d.join("bucket.away")).unwrap();
    std::fs::write(&bucket, b"").unwrap();
    let op = away(-16 * M);
    let (got, _) = send(&mut ops, edit_intent(&w, operator, 7, got.version, op)).await;
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "operator.not-confirmed")
    );
    assert!(got.detail.contains("could not be read"), "{got:?}");
    let (status, said) = exchanged(&base, "operator:test:Ada").await;
    assert_eq!(status, 503, "{said}");
    assert!(word(&said, "detail").contains("nothing was allowed"));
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
