//! O20 (#2812) A4: a store no line of `v2/tools/ops/stores.json` covers fails this test. The machine's data folder is
//! made by the stores' own programs' open calls (the account store, pairing and its tokens file, a world's log and
//! its text store with an upload, the gateway's uploads folder with a file kept and one held, and a reseed's store
//! generation label), so a store a task adds there without a line is named here.

use std::path::{Path, PathBuf};

use backup::{Copy, checked_in, list, unlisted};
use directoryd::accounts::start::TEST_ISSUER;
use replica::encode::to_hex;
use replica::ids::{Id, Minter, Scope, sha256};
use replica::world_model::Audience;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "souls-o20-{name}-{}",
        to_hex(&sha256(format!("{:?}", std::thread::current().id()).as_bytes())[..6])
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch folder");
    d
}

/// A machine's data folder with every store this machine's programs make, each opened by its owner.
fn machine(root: &Path) {
    let dir = root.join("directory");
    std::fs::create_dir_all(&dir).expect("directory");
    let accounts =
        directoryd::accounts::store::Store::open(&dir.join("accounts.sqlite")).expect("accounts");
    let a = accounts
        .sign_in(TEST_ISSUER, "person", 1)
        .expect("signed in");
    let pairing = directoryd::pairing::Pairing::open(
        &dir.join("pairing.sqlite"),
        Some(dir.join("gateway-tokens")),
        "http://127.0.0.1:1",
    )
    .expect("pairing");
    let secret = to_hex(&[7u8; 32]);
    let asked = pairing
        .ask(
            &directoryd::pairing::Ask {
                secret_hash: sha256(secret.as_bytes()),
                device: "laptop".into(),
                label: "agent".into(),
                soul: None,
                scope: "soul".into(),
                force: false,
            },
            1,
        )
        .expect("asked");
    pairing
        .approve(&a.account, &asked.code, 1)
        .expect("approved");
    assert!(matches!(
        pairing.poll(&secret, 1 + directoryd::pairing::INTERVAL),
        directoryd::pairing::Poll::Token { .. }
    ));
    let world = root.join("worlds").join("w1");
    std::fs::create_dir_all(&world).expect("world");
    let _log = sim::log::FileStore::open(&world.join("log")).expect("the log");
    let text = sim::text::Store::open_dir(&world.join("log.text"), Minter::new(Scope([1; 16])))
        .expect("text");
    let author = Id::new(Scope([2; 16]), 0).expect("an id");
    let r = text
        .write(b"hello", Audience::Everyone, author)
        .expect("words");
    text.upload(b"a picture", Audience::Everyone, author)
        .expect("an upload");
    text.remove(r, author, 1, sim::text::Grade::Erased)
        .expect("erased");
    text.close();
    // The gateway's uploads (#3697), opened as `gatewayd --uploads <world>/uploads` opens them; a file kept by hash and
    // one held, as it writes them (#6752).
    let uploads = world.join("uploads");
    gatewayd::uploads::Uploads::open(&uploads, std::env::current_exe().expect("a program"), false)
        .expect("the gateway's uploads");
    std::fs::write(uploads.join(UPLOAD), b"a creator's picture").expect("an upload");
    std::fs::write(uploads.join("held").join(UPLOAD), b"a held model").expect("a held upload");
    // A reseed's store generation label (#4954).
    std::fs::write(world.join("generation"), "20261209T120000Z\n").expect("the generation");
    drop((accounts, pairing));
}

/// An upload's name as the gateway keeps it: its hash.
const UPLOAD: &str = "1220aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn a4_every_store_on_a_machine_is_listed() {
    let root = scratch("listed");
    machine(&root);
    let list = checked_in().expect("the list reads");
    assert!(list.iter().any(|e| e.copy == Copy::TextStore));
    assert_eq!(
        unlisted(&root, &list).unwrap(),
        Vec::<String>::new(),
        "every store has a line in stores.json"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a4_an_unlisted_store_fails() {
    let root = scratch("unlisted");
    machine(&root);
    // A store a later task adds (W6's bookmarks, say) without its line.
    std::fs::write(root.join("directory").join("bookmarks.sqlite"), b"x").expect("planted");
    std::fs::write(root.join("worlds").join("w1").join("notes"), b"x").expect("planted");
    let list = checked_in().expect("the list reads");
    assert_eq!(
        unlisted(&root, &list).unwrap(),
        vec![
            "directory/bookmarks.sqlite".to_owned(),
            "worlds/w1/notes".to_owned()
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_line_without_its_copy_or_over_the_bar_is_refused() {
    let line = |copy: &str, ship: u64| {
        format!(
            r#"{{"stores":[{{"name":"x","owner":"o","path":"p","kind":"file","copy":"{copy}","ship_s":{ship}}}]}}"#
        )
    };
    assert!(list(&line("file", 270)).is_ok());
    assert_eq!(list(&line("rsync", 270)).unwrap_err().name, "stores-list");
    assert_eq!(list(&line("file", 301)).unwrap_err().name, "stores-list");
}

#[test]
fn a_sealed_copy_opens_only_under_its_key_and_name() {
    let k = backup::Key::from_passphrase(b"a passphrase long enough").expect("key");
    let sealed = k.seal("store/a", b"words").expect("sealed");
    assert_eq!(k.open("store/a", &sealed).expect("opens"), b"words");
    assert_eq!(
        k.open("store/b", &sealed).unwrap_err().name,
        "backup-sealed"
    );
    let other = backup::Key::from_passphrase(b"another passphrase, long").expect("key");
    assert_eq!(
        other.open("store/a", &sealed).unwrap_err().name,
        "backup-sealed"
    );
}

#[test]
fn w3b_placed_identity_and_private_authority_recovery_stores_are_covered() {
    use directoryd::directory::store::{Store, When};
    let root = scratch("w3b-placed");
    machine(&root);
    let world = directoryd::worlds::create::NameRecord {
        name: "created".into(),
        lineage: [3; 16],
        zone: Id::new(Scope([1; 16]), 0).unwrap(),
        creator: Id::new(Scope([2; 16]), 0).unwrap(),
        source: [1; 16],
    };
    let folder = directoryd::directory::folder::Folder::new(root.join("worlds/directory"));
    folder
        .put(
            &directoryd::worlds::create::NameRecord::key(&world.name),
            &world.to_bytes().unwrap(),
            When::Absent,
        )
        .unwrap();
    folder
        .put(
            "world-create/request",
            b"owned pending identity",
            When::Absent,
        )
        .unwrap();
    let backup = root.join("directory/placement-backup");
    std::fs::create_dir_all(&backup).unwrap();
    std::fs::write(backup.join("request"), world.to_bytes().unwrap()).unwrap();
    for name in ["tokens", "tokens.souls"] {
        std::fs::write(
            root.join("worlds/w1").join(name),
            b"derived world-bound authority",
        )
        .unwrap();
    }
    assert!(unlisted(&root, &checked_in().unwrap()).unwrap().is_empty());
    let held = folder
        .get(&directoryd::worlds::create::NameRecord::key("created"))
        .unwrap()
        .unwrap();
    assert_eq!(
        directoryd::worlds::create::NameRecord::read(&held.bytes).unwrap(),
        world
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn i6752_a_worlds_uploads_and_generation_ship_with_its_stores_and_come_back() {
    use directoryd::directory::folder::Folder;
    let root = scratch("i6752");
    machine(&root);
    let names: Vec<String> = backup::world_stores("w1")
        .expect("the list reads")
        .into_iter()
        .map(|e| e.name)
        .collect();
    for n in ["uploads", "generation", "text", "world-tokens"] {
        assert!(
            names.contains(&n.to_owned()),
            "{n} is one of the world's stores: {names:?}"
        );
    }
    assert!(!names.contains(&"log".to_owned()), "O3 ships the log");
    // The world's shipper, as `worldd serve` runs it: every one of the world's stores, from the world's folder.
    let world = root.join("worlds").join("w1");
    let bucket = Folder::new(root.join("bucket"));
    let key = backup::Key::from_passphrase(b"a test passphrase, never production's").expect("key");
    let mut shipper = backup::Shipper::new(
        bucket,
        key,
        world.clone(),
        backup::world_stores("w1").unwrap(),
        root.join("staging"),
    );
    shipper.strip = "worlds/w1/".into();
    let shipped: Vec<String> = shipper
        .due(&|| 1)
        .all()
        .expect("ships")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert!(
        shipped.contains(&"uploads".to_owned()) && shipped.contains(&"generation".to_owned()),
        "{shipped:?}"
    );
    // A blank machine: the bucket and the passphrase alone.
    let back = root.join("back");
    let bucket = Folder::new(root.join("bucket"));
    let key = backup::Key::from_passphrase(b"a test passphrase, never production's").expect("key");
    let restored = backup::restore(
        &bucket,
        Some(&key),
        &backup::world_stores("w1").unwrap(),
        &back,
        "worlds/w1/",
    )
    .expect("restores");
    assert!(
        restored.iter().any(|r| r.name == "uploads" && r.files == 2),
        "{restored:?}"
    );
    assert_eq!(
        std::fs::read(back.join("uploads").join(UPLOAD)).unwrap(),
        b"a creator's picture"
    );
    assert_eq!(
        std::fs::read(back.join("uploads/held").join(UPLOAD)).unwrap(),
        b"a held model"
    );
    assert_eq!(
        supervisor::generation(&back).expect("reads"),
        Some("20261209T120000Z".to_owned()),
        "the label comes back"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn i7797_a_worlds_facts_and_world_json_ship_and_a_reseeds_come_back() {
    use directoryd::directory::folder::Folder;
    let root = scratch("i7797");
    let world = root.join("worlds").join("w1");
    std::fs::create_dir_all(&world).expect("world");
    // Placed: the world's facts and its world.json, as `worldd seed` writes them.
    std::fs::write(world.join("facts.json"), br#"{"world":"placed"}"#).unwrap();
    std::fs::write(world.join("world.json"), br#"{"name":"w1"}"#).unwrap();
    let names: Vec<String> = backup::world_stores("w1")
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert!(
        names.contains(&"facts".to_owned()) && names.contains(&"world-json".to_owned()),
        "{names:?}"
    );
    let key =
        || backup::Key::from_passphrase(b"a test passphrase, never production's").expect("key");
    let mut shipper = backup::Shipper::new(
        Folder::new(root.join("bucket")),
        key(),
        world.clone(),
        backup::world_stores("w1").unwrap(),
        root.join("staging"),
    );
    shipper.strip = "worlds/w1/".into();
    let shipped = |s: Vec<backup::Shipped>| s.into_iter().map(|s| s.name).collect::<Vec<_>>();
    let first = shipped(shipper.due(&|| 1).all().expect("ships"));
    assert!(
        first.contains(&"facts".to_owned()) && first.contains(&"world-json".to_owned()),
        "{first:?}"
    );
    // Sealed: the copy is not the facts' bytes.
    let copy = std::fs::read(root.join("bucket/store/worlds/w1/facts")).unwrap();
    assert!(
        !copy.windows(6).any(|w| w == b"placed"),
        "the copy is sealed"
    );
    // A2: a reseed writes new facts; the shipper's next round ships them, and a restore gets the new ones.
    std::fs::write(world.join("facts.json"), br#"{"world":"reseeded"}"#).unwrap();
    let again = shipped(shipper.due(&|| 1 + 271_000_000).all().expect("ships"));
    assert_eq!(again, vec!["facts".to_owned()], "only what changed ships");
    let back = root.join("back");
    backup::restore(
        &Folder::new(root.join("bucket")),
        Some(&key()),
        &backup::world_stores("w1").unwrap(),
        &back,
        "worlds/w1/",
    )
    .expect("restores");
    assert_eq!(
        std::fs::read(back.join("facts.json")).unwrap(),
        br#"{"world":"reseeded"}"#
    );
    assert_eq!(
        std::fs::read(back.join("world.json")).unwrap(),
        br#"{"name":"w1"}"#
    );
    let _ = std::fs::remove_dir_all(root);
}

/// #9580: a folder whose restore was cut off may lack any file, so none of its stores is copied, whichever it has.
#[test]
fn a_folder_whose_restore_was_cut_off_ships_nothing() {
    let root = scratch("cut-off");
    std::fs::write(root.join("facts.json"), "{}").unwrap();
    let stores = backup::world_stores("w1").unwrap();
    let facts = stores.iter().find(|e| e.name == "facts").unwrap();
    let copy = || {
        let e = backup::Entry {
            path: "facts.json".into(),
            ..facts.clone()
        };
        backup::copy(&root, &e, &Default::default(), &root.join("staging"))
    };
    assert!(copy().unwrap().is_some(), "a folder without the mark");
    std::fs::write(root.join(backup::UNFINISHED), "").unwrap();
    assert_eq!(copy().unwrap_err().name, "restore-unfinished");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_folder_that_cannot_be_read_is_a_failure_and_never_an_empty_one() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("unreadable");
    let world = root.join("worlds/w1");
    for (f, text) in [
        ("uploads/kept", "a picture"),
        ("uploads/held/model", "a held model"),
        ("log.text/text", "words"),
        ("log.text/removed", ""),
        ("log.text/uploads/1", "a picture in words"),
        ("boot", "a boot"),
        ("entries/bench.json", "a bench"),
        ("library/sign.json", "a sign"),
    ] {
        std::fs::create_dir_all(world.join(f).parent().unwrap()).unwrap();
        std::fs::write(world.join(f), text).unwrap();
    }
    let stores = backup::world_stores("w1").unwrap();
    let copy = |name: &str| {
        let e = stores.iter().find(|e| e.name == name).unwrap();
        backup::copy(&root, e, &Default::default(), &root.join("staging"))
    };
    let mode = |at: &Path, mode: u32| {
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode)).unwrap()
    };
    for (name, folder, files) in [
        ("uploads", "uploads/held", 2),
        ("text", "log.text/uploads", 3),
        ("support", "entries", 3),
    ] {
        let whole = copy(name).unwrap().expect("there");
        assert_eq!(whole.len(), files, "{name}");
        let at = world.join(folder);
        mode(&at, 0);
        assert!(std::fs::read_dir(&at).is_err(), "planted (not as root)");
        let e = copy(name).expect_err("no copy without what could not be read");
        assert!(e.name == "io" && e.detail.contains(folder), "{e:?}");
        mode(&at, 0o755);
        assert_eq!(copy(name).unwrap().unwrap(), whole, "{name}: whole again");
        // One that is not there is empty.
        std::fs::remove_dir_all(&at).unwrap();
        assert_eq!(copy(name).unwrap().unwrap().len(), files - 1, "{name}");
    }
    // The store's own folder: not there is no store yet; one that does not answer is a failure.
    std::fs::remove_dir_all(world.join("uploads")).unwrap();
    assert_eq!(copy("uploads").unwrap(), None);
    std::os::unix::fs::symlink(world.join("uploads"), world.join("uploads")).unwrap();
    assert_eq!(copy("uploads").unwrap_err().name, "io");
    let _ = std::fs::remove_dir_all(&root);
}

/// #9580: which of the supports the bucket keeps a restore tries, and in what order: the newest that was in force by the
/// end of the log it restores, the ones before it, then the ones from after it, the nearest first.
#[test]
fn a_restore_tries_the_newest_support_that_is_not_past_the_end_of_its_log() {
    use directoryd::directory::store::{Memory, Store, When};
    let bucket = Memory::default();
    let key = backup::Key::from_passphrase(b"a test passphrase, never production's").expect("key");
    let order = |bucket: &Memory, end| -> Vec<(String, bool)> {
        let all = backup::supports_for(bucket, Some(&key), "w1", None, end).unwrap();
        let short = |what: &str| match what.split("from record ").nth(1) {
            Some(rest) => rest.split(',').next().unwrap().to_owned(),
            None => what.to_owned(),
        };
        let name = |what: &str| match what.split_once(", not the same as ") {
            Some((newest, k)) => format!("{newest}, not {}", short(k)),
            None => short(what),
        };
        all.iter().map(|f| (name(&f.what), f.late)).collect()
    };
    let is = |got: Vec<(String, bool)>, want: &[(&str, bool)]| {
        let want: Vec<_> = want.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect();
        assert_eq!(got, want);
    };
    is(order(&bucket, 500), &[]);
    // A program that keeps none but the newest wrote this one.
    let newest = "store/worlds/w1/support";
    let put = |text: &[u8], when: When| {
        bucket
            .put(newest, &key.seal(newest, text).unwrap(), when)
            .unwrap()
    };
    let tag = put(b"a", When::Absent);
    is(order(&bucket, 500), &[("its newest copy", false)]);
    let kept = backup::Supports::of("w1", None);
    for (epoch, record, text) in [(1, 0, b"a"), (2, 300, b"b"), (3, 600, b"c"), (3, 700, b"d")] {
        let since = backup::Since {
            generation: None,
            epoch,
            record,
        };
        kept.keep(&bucket, &key, &since, text)
            .unwrap()
            .expect("written");
    }
    let (a, b, c, d) = (
        "0 of claim 1",
        "300 of claim 2",
        "600 of claim 3",
        "700 of claim 3",
    );
    // The newest copy is not the newest of those kept: an operator put this one back, or an older program wrote it.
    let n = "its newest copy";
    is(
        order(&bucket, 650),
        &[
            ("its newest copy, not 600 of claim 3", false),
            (c, false),
            (b, false),
            (a, false),
            (d, true),
        ],
    );
    let tag = put(b"d", When::Is(&tag));
    is(
        order(&bucket, 700),
        &[(d, false), (n, false), (c, false), (b, false), (a, false)],
    );
    // The log that is left ends before the last two came into force: they come last.
    is(
        order(&bucket, 599),
        &[(b, false), (a, false), (c, true), (d, true), (n, true)],
    );
    // One that is like none of them was written after them all, or its world was lost before it was kept: the line names
    // the kept one it goes before.
    put(b"e", When::Is(&tag));
    is(
        order(&bucket, 599),
        &[
            ("its newest copy, not 300 of claim 2", false),
            (b, false),
            (a, false),
            (c, true),
            (d, true),
        ],
    );
    let none = backup::supports_for(&bucket, None, "w1", None, 599);
    assert_eq!(none.err().expect("no key").name, "backup-key");
}
