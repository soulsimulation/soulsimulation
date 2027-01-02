use super::*;

/// #8398: the files a start writes are written at the same time (one waits here for another to begin), and when
/// several fail the refusal is the first in the list's order, whichever failed first, once every one has ended.
#[test]
fn i8398_writes_run_at_once_and_the_refusal_named_is_the_lists_first() {
    let (tell, told) = channel::<()>();
    at_once(vec![
        Box::new(move || {
            told.recv_timeout(std::time::Duration::from_secs(30))
                .map_err(|e| format!("the second never began beside the first: {e}"))
        }),
        Box::new(move || tell.send(()).map_err(|e| e.to_string())),
    ])
    .expect("both ran at once");

    let ended = std::sync::atomic::AtomicUsize::new(0);
    let end = |r: R<()>| {
        ended.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        r
    };
    let (tell, told) = channel::<()>();
    let e = at_once(vec![
        Box::new(|| end(Ok(()))),
        Box::new(move || {
            // Fails only once the third has failed.
            let _ = told.recv_timeout(std::time::Duration::from_secs(30));
            end(Err("the second".into()))
        }),
        Box::new(move || {
            let r = end(Err("the third".into()));
            let _ = tell.send(());
            r
        }),
    ])
    .expect_err("two failed");
    assert_eq!(e, "the second");
    assert_eq!(ended.into_inner(), 3, "every write ended first");
}

/// #4092: every body slot the entries declare is registered or counted under one reason. A one-seat tier naming
/// the two-seat bench entry offers its slot 1, not 2; a toilet whose def has no slots offers none of its entry's; a
/// pew with both slots offers both. Each kind is named unlike its entry (`core:toilet` would be `eden:toilet`'s own).
#[test]
fn every_declared_seat_is_offered_or_named_with_its_reason() {
    let thing = |id: &str, r: &str, entry: &str, slots: &str| {
        format!(
            r#"{{"id": "{id}", "def": "{r}", "ref": "{r}", "parent": null, "pose": [0, 0, 0, 0],
                "world": [0, 0, 0, 0], "scale_ppm": 1000000, "entry": "{entry}", "slots": [{slots}]}}"#
        )
    };
    let slot = |n: u8, x: i32| {
        format!(r#"{{"n": {n}, "id": "s{n}", "kind": "sit", "at": [{x}, 450, 0], "yaw": 0}}"#)
    };
    let facts = format!(
        r#"{{"format": "souls/import-eden/1",
            "kinds": [{{"ref": "core-tier@2", "hash": "aa", "name": "core:mars_tier", "form": "point"}},
                      {{"ref": "core-toilet@1", "hash": "bb", "name": "core:mars_toilet", "form": "point"}},
                      {{"ref": "core-pew@1", "hash": "cc", "name": "core:mars_pew", "form": "point"}}],
            "things": [{}, {}, {}],
            "doors": [], "places": [], "bake": {{}}, "byRef": {{}}}}"#,
        thing("e_tier", "core-tier@2", "eden:bench", &slot(1, 0)),
        thing("e_toilet", "core-toilet@1", "eden:toilet", ""),
        thing(
            "e_pew",
            "core-pew@1",
            "eden:bench",
            &format!("{}, {}", slot(1, -300), slot(2, 300))
        ),
    );
    let im = import_eden::load(&facts).expect("loads");
    let entry = |text: &str| json::parse(text).expect("an entry");
    let kinds = vec![
        (
            "eden:bench".to_owned(),
            entry(
                r#"{"kind": "eden:bench", "slots": {
                    "left": {"admits": "body", "posture": "sit", "at_mm": [-300, 450, 0], "stand": "fl"},
                    "right": {"admits": "body", "posture": "sit", "at_mm": [300, 450, 0], "stand": "fr"}},
                  "points": {"fl": {"role": "stand", "at_mm": [-300, 0, 600]},
                             "fr": {"role": "stand", "at_mm": [300, 0, 600]}}}"#,
            ),
        ),
        (
            "eden:toilet".to_owned(),
            entry(
                r#"{"kind": "eden:toilet", "slots": {
                    "s": {"admits": "body", "posture": "sit", "at_mm": [0, 420, 0], "stand": "f"}},
                  "points": {"f": {"role": "stand", "at_mm": [0, 0, 600]}}}"#,
            ),
        ),
    ];
    let (found, all) = import_eden::body_slots(&im.tree, &kinds);
    let mut offered: Vec<_> = found.iter().map(|s| (s.thing, s.slot)).collect();
    offered.sort();
    let (tier, toilet, pew) = (im.nodes["e_tier"], im.nodes["e_toilet"], im.nodes["e_pew"]);
    let mut want = vec![(tier, 1u64), (pew, 1), (pew, 2)];
    want.sort();
    assert_eq!(offered, want);
    let mut not_on = not_on_things(&im.tree, &kinds);
    not_on.sort_by_key(|t| t.thing != tier);
    assert_eq!(
        not_on,
        vec![
            NotOnThing {
                thing: tier,
                entry: "eden:bench".into(),
                slots: vec![2],
                own: vec![1],
            },
            NotOnThing {
                thing: toilet,
                entry: "eden:toilet".into(),
                slots: vec![1],
                own: vec![],
            },
        ]
    );
    // Every declared slot is offered or named: 5 declared, 3 offered, 2 named.
    let named: usize = not_on.iter().map(|t| t.slots.len()).sum();
    assert_eq!((all, found.len() + named), (5, 5));
}

/// #6481: the two shaped entries read their shapes, and a proposal lasts what the kind says (`roles.lasts_s`), else
/// three minutes for a kind with a shape; a `lasts_s` that is not a whole number of seconds above zero is refused.
#[test]
fn i6481_a_kind_says_how_long_its_proposal_lasts() {
    let read = |t: &str| json::parse(t).unwrap();
    let ring = read(include_str!(
        "../../../../../content/kinds/story_circle/oral_story_circle.json"
    ));
    let rows = read(include_str!(
        "../../../../../content/kinds/calisthenics/group_jumping_jacks.json"
    ));
    let kinds = activity_kinds(&[
        ("eden:a".to_owned(), ring.clone()),
        ("eden:b".to_owned(), rows),
    ])
    .unwrap();
    for k in &kinds {
        assert!(
            k.roles.iter().any(|r| r.shape.is_some()),
            "{}",
            k.name.as_str()
        );
        assert_eq!(k.proposal_lasts, 180_000_000);
    }
    let with = |v: &str| {
        let mut e = ring.clone();
        if let Json::Obj(top) = &mut e
            && let Some((_, Json::Obj(roles))) = top.iter_mut().find(|(k, _)| k == "roles")
        {
            roles.push(("lasts_s".to_owned(), json::parse(v).unwrap()));
        }
        activity_kinds(&[("eden:a".to_owned(), e)])
    };
    assert_eq!(with("90").unwrap()[0].proposal_lasts, 90_000_000);
    assert!(with("0").is_err());
    assert!(with("\"long\"").is_err());
}

/// 0.134 T1, T2 and T3: each `content/kinds/together` entry is an activity kind of two roles, each aiming the entry's move at
/// the other, and the world serves each by its name (`activities.json`), so a client offers it with no pin of its own.
#[test]
fn t1_together_entries_are_the_activity_kinds_the_client_offers() {
    let read = |t: &str| json::parse(t).unwrap();
    let entries = vec![
        (
            "eden:dance_together".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/dance_together.json"
            )),
        ),
        (
            "eden:handshake".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/handshake.json"
            )),
        ),
        (
            "eden:high_five".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/high_five.json"
            )),
        ),
        (
            "eden:hug".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/hug.json"
            )),
        ),
        (
            "eden:hold_hands".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/hold_hands.json"
            )),
        ),
        (
            "eden:follow".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/follow.json"
            )),
        ),
    ];
    let kinds = activity_kinds(&entries).unwrap();
    for (k, mv) in kinds
        .iter()
        .zip(["dance", "", "handshake", "high_five", "hold_hand", "hug"])
    {
        println!("{}", k.name.as_str());
        assert_eq!(k.roles.len(), 2);
        // 0.135 G2: following names no move; its first role follows.
        if mv.is_empty() {
            assert!(k.roles.iter().all(|r| r.mv.is_none()));
            assert_eq!(k.follows.as_ref().map(Name::as_str), Some("eden:one"));
            continue;
        }
        assert_eq!(k.follows, None);
        // 0.135 G3: hold hands' two stand shoulder to shoulder, facing one way. #7534: the dance's others stand in a
        // ring sized by who joined, 1 m apart, facing its middle, in place of a list of eight.
        if mv == "hold_hand" {
            let s: Vec<(Vec3, i64)> = k.roles.iter().flat_map(|r| r.stands.clone()).collect();
            assert_eq!(
                s,
                vec![
                    (Vec3::new(-290_000, 0, 0), 0),
                    (Vec3::new(290_000, 0, 0), 0)
                ]
            );
        }
        if mv == "dance" {
            assert_eq!(k.roles.iter().map(|r| r.stands.len()).sum::<usize>(), 0);
            let ring = k.roles[1]
                .shape
                .as_ref()
                .expect("the dance's others in a shape");
            assert!(
                matches!(ring.shape, replica::arrange::Shape::Ring)
                    && ring.apart == Some(1_000_000)
                    && matches!(ring.facing, replica::arrange::Facing::Centre),
                "a ring 1 m apart facing its middle: {ring:?}"
            );
        }
        // 0.134 T3: the dance takes up to its links' 31 (#7534), on the beat; each touch is a pair.
        let dance = mv == "dance";
        assert_eq!(
            (k.most, k.beat),
            if dance { (31, true) } else { (2, false) }
        );
        for r in &k.roles {
            assert_eq!(
                r.mv.as_ref().map(Name::as_str),
                Some(format!("souls:{mv}").as_str())
            );
        }
    }
    // 0.135 G3: and 0.135 E1's two, whose pins hold their stands too.
    let more = [
        (
            "eden:fist_bump".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/fist_bump.json"
            )),
        ),
        (
            "eden:harvest_together".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/together/harvest_together.json"
            )),
        ),
    ];
    // The client offers them by the names the world serves (`activities.json`), never its own copy of a pin.
    let all: Vec<_> = entries.iter().chain(&more).cloned().collect();
    let kinds: Vec<_> = kinds
        .into_iter()
        .chain(activity_kinds(&more).unwrap())
        .collect();
    let served = served_activities(&all, &kinds, &worldd::moves::library().unwrap());
    assert_eq!(
        served.get("format").and_then(Json::str),
        Some("souls-activities/1")
    );
    let list = served.get("activities").and_then(Json::arr).unwrap();
    assert_eq!(list.len(), kinds.len());
    for (a, k) in list.iter().zip(&kinds) {
        assert_eq!(a.get("name").and_then(Json::str), Some(k.name.as_str()));
    }
    let one = |kind: &str| {
        list.iter()
            .find(|a| a.get("kind").and_then(Json::str) == Some(kind))
            .unwrap()
    };
    let hug = one("eden:hug");
    assert_eq!(hug.get("word").and_then(Json::str), Some("hug"));
    assert_eq!(
        hug.get("card").and_then(Json::str),
        Some("A hug for two: offer it, and it starts when the other accepts.")
    );
    assert_eq!(hug.get("offerer").and_then(Json::str), Some("eden:one"));
    assert_eq!(hug.get("asks"), Some(&Json::Int(1)));
    assert!(
        hug.get("near_m").is_some() && hug.get("at").is_none(),
        "a hug is anywhere, within its reach"
    );
    // #7534: its others stand in a ring sized by who joined, up to its link's 30.
    assert_eq!(one("eden:dance_together").get("asks"), Some(&Json::Int(30)));
    assert!(
        one("eden:dance_together").get("near_m").is_none(),
        "a dance checks no distance"
    );
    assert!(
        one("eden:follow").get("near_m").is_none(),
        "following checks no distance"
    );
    assert_eq!(
        one("eden:harvest_together").get("at").and_then(Json::str),
        Some("eden:harvest_together"),
        "a harvest is played at its basket"
    );
}

/// #6373: what a role needs, whether it turns and who may offer are read from the entry, never from its shape. The
/// carry offers in its front, needs none at its side and turns nobody; the hall panel (three roles, 125 members, as
/// the carry's shape was) is not offered, its first role taking four places; frisbee's three one each take is.
#[test]
fn roles_least_turns_and_offerer_come_from_the_entry() {
    let read = |t: &str| json::parse(t).unwrap();
    let entries = [
        (
            "mars:carry".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/construction/carry.json"
            )),
        ),
        (
            "eden:hall_panel".to_owned(),
            read(include_str!("../../../../../content/kinds/hall/panel.json")),
        ),
        (
            "eden:frisbee".to_owned(),
            read(include_str!(
                "../../../../../content/kinds/play/frisbee.json"
            )),
        ),
    ];
    let kinds = activity_kinds(&entries).unwrap();
    let of = |k: &str| {
        kinds
            .iter()
            .find(|a| a.name.as_str().starts_with(&format!("{k}_activity@")))
            .unwrap()
    };
    let facts = |k: &ActivityKind| -> Vec<(String, usize, usize, bool)> {
        k.roles
            .iter()
            .map(|r| (r.name.as_str().to_owned(), k.places(r), r.least, r.turns))
            .collect()
    };
    let row = |n: &str, p, l, t| (n.to_owned(), p, l, t);
    let carry = of("mars:carry");
    assert_eq!(
        facts(carry),
        [
            row("mars:front", 1, 1, false),
            row("mars:back", 1, 1, false),
            row("mars:side", 4, 0, false),
            row("mars:stay", 4, 0, false)
        ]
    );
    let offerer = |k: &ActivityKind| k.offerer().map(|r| r.name.as_str().to_owned());
    assert_eq!(offerer(carry).as_deref(), Some("mars:front"));
    let panel = of("eden:hall_panel");
    assert_eq!(
        facts(panel),
        [
            row("eden:speaker", 4, 1, true),
            row("eden:listener", 120, 0, true),
            row("eden:moderator", 1, 1, true)
        ]
    );
    assert_eq!((panel.most, offerer(panel)), (125, None));
    let frisbee = of("eden:frisbee");
    assert_eq!(offerer(frisbee).as_deref(), Some("eden:end_a"));
    assert_eq!(
        frisbee.roles.iter().map(|r| r.least).collect::<Vec<_>>(),
        [1, 1, 0]
    );
    // The served facts say the same: the panel has no offerer.
    let served = served_activities(&entries, &kinds, &worldd::moves::library().unwrap());
    let list = served.get("activities").and_then(Json::arr).unwrap();
    let said = |k: &str| {
        list.iter()
            .find(|a| a.get("kind").and_then(Json::str) == Some(k))
            .and_then(|a| a.get("offerer"))
            .and_then(Json::str)
            .map(str::to_owned)
    };
    assert_eq!(said("mars:carry").as_deref(), Some("mars:front"));
    // #5434: its role apart from the crew is said so and is not among the places an offer asks for (a back and
    // four sides); a join that names no role never takes it.
    let carry = list
        .iter()
        .find(|a| a.get("kind").and_then(Json::str) == Some("mars:carry"))
        .unwrap();
    assert_eq!(carry.get("asks"), Some(&Json::Int(5)));
    let apart: Vec<&str> = carry
        .get("roles")
        .and_then(Json::arr)
        .unwrap()
        .iter()
        .filter(|r| r.get("crew") == Some(&Json::Bool(false)))
        .filter_map(|r| r.get("role").and_then(Json::str))
        .collect();
    assert_eq!(apart, ["mars:stay"]);
    assert_eq!(said("eden:hall_panel"), None);
    assert_eq!(said("eden:frisbee").as_deref(), Some("eden:end_a"));
}

#[test]
fn v9b_public_history_live_binds_restored_header_and_refuses_unsafe_exports() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local")
        .join(format!("v9b-history-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut header = archive::script::world(0, 0, None).header;
    let key = Key {
        node: header.zone,
        level: Level::Full,
        audience: Audience::Everyone,
    };
    public_history_live(&dir, "original-instance", &header, &key).unwrap();
    let read = || std::fs::read_to_string(dir.join("history/live")).unwrap();
    let first = read();
    let locator = json::parse(&first).unwrap();
    assert_eq!(
        locator.get("world").and_then(Json::str),
        Some("original-instance")
    );
    assert_eq!(
        locator.get("lineage").and_then(Json::str),
        Some(to_hex(&header.lineage.0).as_str())
    );
    let expected = format!("../views/{}/", stream::dir(&header, &key));
    assert_eq!(
        locator.get("stream").and_then(Json::str),
        Some(expected.as_str())
    );
    assert!(expected.ends_with("/1/everyone/"));
    public_history_live(&dir, "original-instance", &header, &key).unwrap();
    assert_eq!(
        read(),
        first,
        "same restored identity has stable navigation bytes"
    );
    header.epoch += 1;
    header = Header::read(&encode(&header.to_value()).unwrap()).unwrap();
    public_history_live(&dir, "restored-instance", &header, &key).unwrap();
    let restored = read();
    assert!(restored.contains(&stream::dir(&header, &key)));
    assert!(!restored.contains("original-instance"));
    assert!(public_history_live(&dir, "../foreign", &header, &key).is_err());
    let private = Key {
        audience: Audience::Of(header.zone),
        ..key
    };
    assert!(public_history_live(&dir, "restored-instance", &header, &private).is_err());
    assert_eq!(read(), restored);
    std::fs::remove_file(dir.join("history/live")).unwrap();
    std::os::unix::fs::symlink(dir.join("outside"), dir.join("history/live")).unwrap();
    assert!(public_history_live(&dir, "restored-instance", &header, &key).is_err());
    assert!(!dir.join("outside").exists());
    std::fs::remove_file(dir.join("history/live")).unwrap();
    std::fs::remove_dir(dir.join("history")).unwrap();
    std::fs::create_dir(dir.join("outside")).unwrap();
    std::os::unix::fs::symlink(dir.join("outside"), dir.join("history")).unwrap();
    assert!(public_history_live(&dir, "restored-instance", &header, &key).is_err());
    assert!(!dir.join("outside/live").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A first start writes `history/live` while the archive's copies go out on their own thread, and both make
/// `history`: whichever comes second, between its look and its making, finds the other's folder and goes on. A
/// link or a file put there at that moment is refused as ever, and nothing is written through it.
#[test]
fn i8398_a_history_folder_made_by_another_thread_meanwhile_is_taken() {
    let dir = std::env::temp_dir().join(format!("history-meanwhile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("outside")).unwrap();
    let header = archive::script::world(0, 0, None).header;
    let key = Key {
        node: header.zone,
        level: Level::Full,
        audience: Audience::Everyone,
    };
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = Under {
        store: bucket,
        prefix: "w/".into(),
    };
    let history = dir.join("history");
    let again = Again::new(under, history.clone(), header.stored().to_vec());
    let live = || public_history_live(&dir, "a-world", &header, &key);
    let copy = || again.place("header", header.stored()).map_err(refusal);
    let meanwhile = |other: fn(&Path, &Path)| {
        let (history, outside) = (history.clone(), dir.join("outside"));
        BETWEEN.set(Some(Box::new(move || other(&history, &outside))));
    };
    let folder = |at: &Path, _: &Path| std::fs::create_dir(at).unwrap();
    let mut refused = Vec::new();
    for (who, file, write) in [
        ("the start", "live", &live as &dyn Fn() -> R<()>),
        ("a copy", "header", &copy as &dyn Fn() -> R<()>),
    ] {
        meanwhile(folder);
        match write() {
            Ok(()) => assert!(history.join(file).is_file()),
            Err(e) => refused.push(format!("{who}: {e}")),
        }
        std::fs::remove_dir_all(&history).unwrap();
        meanwhile(|at, outside| std::os::unix::fs::symlink(outside, at).unwrap());
        assert!(write().is_err(), "{who} through a link");
        std::fs::remove_file(&history).unwrap();
        meanwhile(|at, _| std::fs::write(at, b"a file").unwrap());
        assert!(write().is_err(), "{who} over a file");
        assert_eq!(std::fs::read(&history).unwrap(), b"a file");
        std::fs::remove_file(&history).unwrap();
    }
    assert_eq!(std::fs::read_dir(dir.join("outside")).unwrap().count(), 0);
    assert!(refused.is_empty(), "{refused:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn public_boot_carries_only_a_valid_regular_catalogue() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local")
        .join(format!("b15-public-boot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("facts.json"), b"{}").unwrap();
    let header = archive::script::world(0, 0, None).header;
    let legacy = public_boot(&dir, &header).unwrap();
    let Value::Map(old) = replica::encode::decode(&legacy).unwrap().value else {
        panic!("map");
    };
    assert!(!old.contains_key(&7));
    let catalogue = br#"{"format":"souls/bodies/1","bodies":[{"preset":"large","hash":"0000000000000000000000000000000000000000000000000000000000000000","size":"large","height":1800,"hover":0}]}"#;
    std::fs::write(dir.join("bodies.json"), catalogue).unwrap();
    let Value::Map(new) = replica::encode::decode(&public_boot(&dir, &header).unwrap())
        .unwrap()
        .value
    else {
        panic!("map");
    };
    assert_eq!(new.get(&7), Some(&Value::Bytes(sha256(catalogue).to_vec())));
    for (key, value) in old {
        assert_eq!(new.get(&key), Some(&value));
    }
    std::fs::write(dir.join("bodies.json"), b"{}").unwrap();
    assert!(public_boot(&dir, &header).is_err());
    std::fs::remove_file(dir.join("bodies.json")).unwrap();
    assert_eq!(public_boot(&dir, &header).unwrap(), legacy);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("facts.json", dir.join("bodies.json")).unwrap();
        assert!(public_boot(&dir, &header).is_err());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn imported_birth_choices_are_private_bound_and_atomic() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local")
        .join(format!("b15-import-births-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let header = archive::script::world(0, 0, None).header;
    let hash = "11".repeat(32);
    let text = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"chosen","hash":"{hash}","size":"standard","height":1750}}]}}"#
    );
    std::fs::write(dir.join("bodies.json"), &text).unwrap();
    let catalogue = skills::wear::Catalogue::read(&text).unwrap();
    let soul = Id::new(Scope([0x4b; 16]), 0).unwrap();
    let soul_text = directoryd::accounts::principal_text(soul);
    let zone = directoryd::accounts::principal_text(header.zone);
    let row = format!(r#"{{"soul":"{soul_text}","entry":"{zone}","asked":0,"body":"{hash}"}}"#);
    let make = |lineage: &str, zone: &str, digest: &str, rows: &str| {
        format!(
            r#"{{"format":"souls-births/1","world":"old-garden","lineage":"{lineage}","zone":"{zone}","catalogueHash":"{digest}","births":[{rows}]}}"#
        )
    };
    let lineage = to_hex(&header.lineage.0);
    let digest = to_hex(&sha256(text.as_bytes()));
    let valid = make(&lineage, &zone, &digest, &row);
    let mut born = BTreeMap::new();
    let mut looks = BTreeMap::new();
    imported_births(&dir, &header, &catalogue, &mut born, &mut looks).unwrap();
    assert!(
        born.is_empty(),
        "absent private file leaves defaults unchanged"
    );
    std::fs::write(dir.join("births.json"), &valid).unwrap();
    imported_births(&dir, &header, &catalogue, &mut born, &mut looks).unwrap();
    assert_eq!(born.get(&soul), Some(&[0x11; 32]));
    assert!(looks.is_empty(), "a row with a body carries no look");
    for invalid in [
        make(&"00".repeat(16), &zone, &digest, &row),
        make(&lineage, "invalid", &digest, &row),
        make(&lineage, &zone, &"00".repeat(32), &row),
        make(&lineage, &zone, &digest, &format!("{row},{row}")),
        make(
            &lineage,
            &zone,
            &digest,
            &row.replace(&hash, &"22".repeat(32)),
        ),
    ] {
        std::fs::write(dir.join("births.json"), invalid).unwrap();
        let before = born.clone();
        assert!(imported_births(&dir, &header, &catalogue, &mut born, &mut looks).is_err());
        assert_eq!(born, before, "no partial installation on refusal");
    }
    // Old Eden's residents: a row with no body may carry a look, and its body is born wearing it.
    let other = Id::new(Scope([0x4c; 16]), 0).unwrap();
    let other_text = directoryd::accounts::principal_text(other);
    let look = r#"{"hair":"bob","height":1.7}"#;
    let quoted = |t: &str| Json::Str(t.into()).to_json();
    let looked = |l: &str| {
        format!(
            r#"{{"soul":"{other_text}","entry":"{zone}","asked":0,"look":{}}}"#,
            quoted(l)
        )
    };
    let both = format!("{row},{}", looked(look));
    std::fs::write(
        dir.join("births.json"),
        make(&lineage, &zone, &digest, &both),
    )
    .unwrap();
    imported_births(&dir, &header, &catalogue, &mut born, &mut looks).unwrap();
    assert_eq!(looks.get(&other).map(Vec::as_slice), Some(look.as_bytes()));
    assert!(!born.contains_key(&other));
    let long = format!(r#"{{"hair":"{}"}}"#, "x".repeat(skills::wear::LOOK_MOST));
    for invalid in [
        row.replace(
            r#""asked":0"#,
            &format!(r#""asked":0,"look":{}"#, quoted(look)),
        ),
        looked("[1]"),
        looked(&long),
    ] {
        let mut fresh = BTreeMap::new();
        std::fs::write(
            dir.join("births.json"),
            make(&lineage, &zone, &digest, &invalid),
        )
        .unwrap();
        assert!(
            imported_births(&dir, &header, &catalogue, &mut BTreeMap::new(), &mut fresh).is_err(),
            "{invalid}"
        );
        assert!(fresh.is_empty(), "no partial installation on refusal");
    }
    std::fs::write(dir.join("births.json"), valid).unwrap();
    let mut explicit = BTreeMap::from([(soul, [0x22; 32])]);
    assert!(
        imported_births(&dir, &header, &catalogue, &mut explicit, &mut looks)
            .unwrap_err()
            .contains("contradictory")
    );
    assert_eq!(explicit[&soul], [0x22; 32]);
    std::fs::write(dir.join("facts.json"), b"{}").unwrap();
    let boot = public_boot(&dir, &header).unwrap();
    std::fs::remove_file(dir.join("births.json")).unwrap();
    assert_eq!(
        public_boot(&dir, &header).unwrap(),
        boot,
        "private choices never enter public boot"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn body_classes_restart_on_the_edited_canonical_geometry() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
    use replica::kinds::sizes::Size;
    let facts = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&facts.text).unwrap();
    let building = imported.nodes["building"];
    let floor = imported.nodes["building/floor-1"];
    let built = build(&facts.text, &[]).unwrap();
    let initial = Replica::start(built.header.stored()).unwrap();
    let (before, _) = recovered_towns(
        &built,
        &initial,
        std::slice::from_ref(&built.part),
        &[],
        &[],
    )
    .unwrap();
    assert!(before.surfaces.contains_key(&floor));
    let mut live = initial.frozen();
    live.apply(&replica::effects::Part::read(&built.part).unwrap())
        .unwrap();
    let sequence = live.version();
    let edited = sim::commit::write(
        &mut live,
        &[Effect {
            envelope: Envelope {
                sequence,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: building,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Remove { node: building },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }],
    )
    .unwrap();
    let records = vec![built.part.clone(), edited.stored().to_vec()];
    let (mut town, mut planner) = recovered_towns(&built, &initial, &records, &[], &[]).unwrap();
    for one in [&mut town, &mut planner] {
        one.prepare_classes([Size::Large]).unwrap();
        assert_eq!(one.tree.to_state(), live.tree().to_state());
        assert!(
            !one.surfaces_for(Size::Standard)
                .unwrap()
                .contains_key(&floor)
        );
        assert!(!one.surfaces_for(Size::Large).unwrap().contains_key(&floor));
    }
    let mut invalid = records;
    invalid.push(vec![0xff]);
    assert!(recovered_towns(&built, &initial, &invalid, &[], &[]).is_err());
}

/// #8253: a world whose row in the directory names America/Los_Angeles (as the site's launcher gives it) starts
/// on Los Angeles's offsets: Mars College 2027's case, UTC−8 on 14 Dec 2026 and UTC−7 on 1 Jul. A zone that cannot
/// be resolved (the directory unreachable, a name the tz database lacks) only stands in: the calendar the world
/// holds is kept. With no zone named anywhere it keeps New York's.
#[test]
fn n8253_a_world_registered_in_los_angeles_starts_on_its_offsets_and_an_unresolved_zone_keeps_its_calendar()
 {
    use directoryd::directory::folder::Folder;
    use directoryd::directory::store::{Store, When};
    use replica::sky::{DAY_US, days_from_civil};
    if !tz_root().join("America/Los_Angeles").is_file() {
        eprintln!("no tz database here: skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("n8253-zone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (lineage, zone) = ([0x27; 16], Id::new(Scope([0x27; 16]), 1).unwrap());
    let row = |tz: Option<&str>| {
        let tz = tz.map_or_else(String::new, |z| format!(r#", "time_zone": "{z}""#));
        format!(
            r#"{{"worlds": [{{"name": "mars-college-2027", "lineage": "{}", "zone": "{}"{tz}}}]}}"#,
            to_hex(&lineage),
            principal_text(zone)
        )
        .into_bytes()
    };
    let store = Folder::new(dir.join("store"));
    let spec = format!("folder:{}", dir.join("store").display());
    let at = |cal: &sim::daylight::Config, y, m, d| {
        let t = days_from_civil(y, m, d) * DAY_US;
        cal.cal
            .offsets
            .iter()
            .take_while(|o| o.0 <= t)
            .last()
            .unwrap()
            .1
            / 3_600_000_000
    };
    let etag = store
        .put(
            directoryd::worlds::list::KEY,
            &row(Some("America/Los_Angeles")),
            When::Absent,
        )
        .unwrap();
    let tz = directory_time_zone(&spec, lineage, zone);
    assert_eq!(tz, Ok(Some("America/Los_Angeles".to_owned())));
    let (la, stand_in) = world_sky(Scope(lineage), &[tz, Ok(None)]);
    assert_eq!((at(&la, 2026, 12, 14), at(&la, 2026, 7, 1)), (-8, -7));
    assert!(!stand_in);

    // The calendar the world then holds is kept when the next start's zone cannot be resolved: the directory does
    // not answer (its store's folder is a file), or the row names a zone the tz database does not hold. Only a
    // zone that resolves replaces it, the world.json's after an unresolved row.
    let held = sim::daylight::Config {
        seed: 8253,
        ..la.clone()
    };
    let unreachable = format!(
        "folder:{}",
        dir.join("store")
            .join(directoryd::worlds::list::KEY)
            .display()
    );
    let failed = directory_time_zone(&unreachable, lineage, zone);
    assert!(failed.is_err(), "{failed:?}");
    for zones in [
        [failed, Ok(None)],
        [Ok(Some("Mars/Olympus_Mons".to_owned())), Ok(None)],
    ] {
        let (sky, stand_in) = world_sky(Scope(lineage), &zones);
        assert!(stand_in, "{zones:?}");
        assert_eq!(at(&sky, 2026, 12, 14), -5, "New York stands in");
        assert_eq!(
            sim::daylight::settle(Some(held.clone()), Some(sky), !stand_in),
            Some((held.clone(), false)),
            "{zones:?}: the held calendar is unchanged"
        );
    }
    let (lisbon, stand_in) = world_sky(
        Scope(lineage),
        &[
            Ok(Some("Mars/Olympus_Mons".to_owned())),
            Ok(Some("Europe/Lisbon".to_owned())),
        ],
    );
    assert!(!stand_in);
    assert_eq!(
        at(&lisbon, 2026, 12, 14),
        0,
        "the world.json's zone, resolved"
    );

    // A row that names no zone (nor its world.json): New York is the world's own.
    store
        .put(directoryd::worlds::list::KEY, &row(None), When::Is(&etag))
        .unwrap();
    let tz = directory_time_zone(&spec, lineage, zone);
    assert_eq!(tz, Ok(None));
    let (ny, stand_in) = world_sky(Scope(lineage), &[tz, Ok(None)]);
    assert_eq!((at(&ny, 2026, 12, 14), stand_in), (-5, false));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn w3c_stored_fork_base_reopens_scoped_nonempty_archive_without_local_checkpoint() {
    use directoryd::directory::folder::Folder;
    use replica::ids::Version;
    use sim::checkpoint::{Blobs, Checkpoints};
    let dir = std::env::temp_dir().join(format!("w3c-scoped-base-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut world = archive::script::world(1, 1, None);
    let mut checkpoints =
        Checkpoints::open(&dir.join("checkpoint"), 1 << 20, Blobs::default()).unwrap();
    let version = Version {
        lineage: world.header.lineage,
        zone: world.header.zone,
        epoch: world.header.epoch,
        sequence: world.tree.next(),
    };
    checkpoints
        .take(&mut world.tree, version, 0, b"scoped archive fixture")
        .unwrap();
    checkpoints.wait().unwrap();
    let bytes = std::fs::read(dir.join("checkpoint/ckpt-00000000000000000000")).unwrap();
    let base = ArchiveBase::read(world.header.stored(), &bytes).unwrap();
    let raw = Folder::new(dir.join("store"));
    let prefix = "h/scoped-world/lineage/";
    let scoped = Under {
        store: &raw,
        prefix: prefix.to_owned(),
    };
    let mut writer = Archiver::open_based(&scoped, "", &base).unwrap();
    writer
        .push(0, archive::script::tick(&mut world, 0, 1, 0))
        .unwrap();
    writer.flush().unwrap();
    drop(writer);
    let head = archive::Head::read(&scoped.get("archive/head").unwrap().unwrap().bytes).unwrap();
    assert!(!head.newest.is_empty());
    assert!(scoped.get(&head.newest).unwrap().is_some());
    assert!(raw.get(&head.newest).unwrap().is_none());
    let missing = dir.join("no-local-checkpoint");
    assert!(!missing.exists());
    let log = OnDisk {
        path: missing.join("log"),
        first: 0,
        end: 0,
        at: None,
        tail: None,
    };
    let reopened = fork_archive_base(
        &raw,
        prefix,
        &missing,
        &world.header,
        b"not a replacement checkpoint",
        &log,
    )
    .unwrap();
    assert_eq!(
        reopened, base,
        "original durable base wins without local cp0"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn w3c_off_keeps_physical_based_delivery_separate_from_legacy_counter() {
    let mut world = archive::script::world(1, 1, None);
    let part = archive::script::tick(&mut world, 0, 1, 0);
    let input = sim::recorder::record(0, &[sim::recorder::Input::Time { real: 1 }]).unwrap();
    sim::recorder::read(&input).unwrap();
    let (ship, shipped) = channel();
    let (archive, archived) = channel();
    let mut off = Off {
        ship,
        to_ship: Handover::gauged(SHIP_WINDOW, &measures::SHIP_QUEUE),
        archive: Some(archive),
        handover: Handover::new(ARCHIVE_WINDOW),
        parts: 0,
        based: true,
        archive_base: 4,
        mark: shipping::Mark::default(),
        floor: None,
        origin: None,
    };
    for (record, bytes, is_input) in [
        (0, &part, false),
        (1, &input, true),
        (4, &input, true),
        (5, &part, false),
    ] {
        off.take(record, bytes, is_input);
        assert_eq!(shipped.try_recv().unwrap(), (record, bytes.clone()));
    }
    assert_eq!(archived.try_recv().unwrap(), (4, input.clone()));
    assert_eq!(archived.try_recv().unwrap(), (5, part.clone()));
    assert!(archived.try_recv().is_err());
    assert_eq!(off.parts, 0);
    let (ship, shipped) = channel();
    let (archive, archived) = channel();
    let mut legacy = Off {
        ship,
        to_ship: Handover::gauged(SHIP_WINDOW, &measures::SHIP_QUEUE),
        archive: Some(archive),
        handover: Handover::new(ARCHIVE_WINDOW),
        parts: 0,
        based: false,
        archive_base: 4,
        mark: shipping::Mark::default(),
        floor: None,
        origin: None,
    };
    for (record, bytes, is_input) in [(10, &input, true), (11, &part, false), (12, &part, false)] {
        legacy.take(record, bytes, is_input);
        assert_eq!(shipped.try_recv().unwrap(), (record, bytes.clone()));
    }
    assert_eq!(archived.try_recv().unwrap(), (0, part.clone()));
    assert_eq!(archived.try_recv().unwrap(), (1, part));
    assert!(archived.try_recv().is_err());
    assert_eq!(legacy.parts, 2);
}

/// Eden, 24 Nov: one archive write the store never answered (`timeout: receive response` on the open day's
/// counts) ended the archiver's thread, and the world ran on with no bundle or day index written for hours. On the
/// S3 stand-in, while a world's parts come, writes refused (503) and writes done whose answers are lost: the
/// archiver never stops, says it is behind in `health.json` meanwhile, and every object, bundle and day index
/// lands with the bytes a store that always answered holds.
#[test]
fn an_archiver_keeps_going_through_a_store_that_does_not_answer_and_every_bundle_lands() {
    use archive::script;
    use directoryd::directory::stand_in::{Fail, KEY_ID, StandIn};
    use directoryd::directory::store::Memory;
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("archiver-persists-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A world over four minutes, a tick a second: four bundles' windows, the last one open until the flush.
    let parts = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Vec<u8>>::new()));
    let logged = std::rc::Rc::clone(&parts);
    let mut w = script::world(
        1,
        2,
        Some(Box::new(move |b: &[u8]| {
            logged.borrow_mut().push(b.to_vec())
        })),
    );
    for t in 0..240u64 {
        script::tick(&mut w, t * 20, 2, 30 * 20);
    }
    let parts = parts.borrow().clone();
    let root = w.tree.node(w.tree.root()).unwrap().id();
    let kind = w.tree.node(w.tree.root()).unwrap().kind().clone();
    // What a store that always answers holds.
    let memory = Memory::default();
    let mut reference = Archiver::open(&memory, "", &w.header, root, kind.clone()).unwrap();
    for (n, p) in parts.iter().enumerate() {
        reference.push(n as u64, p.clone()).unwrap();
    }
    reference.flush().unwrap();
    let expected: Vec<String> = memory.list("").unwrap();
    assert!(
        expected
            .iter()
            .filter(|k| k.starts_with("bundles/"))
            .count()
            >= 5,
        "four bundles and a day index: {expected:?}"
    );

    let s = StandIn::start(1000).unwrap();
    let keys = |k: &str| match k {
        "AWS_ACCESS_KEY_ID" => KEY_ID.to_owned(),
        "AWS_SECRET_ACCESS_KEY" => "stand-in-secret".to_owned(),
        _ => String::new(),
    };
    let bucket = supervisor::bucket::Bucket::parse(&format!("{}/w", s.url("souls")), keys)
        .unwrap()
        .for_world();
    let again = Again::new(
        Under {
            store: Shared(Arc::new(Patient::new(bucket.into()))),
            prefix: "h/w/".into(),
        },
        dir.join("history"),
        w.header.stored().to_vec(),
    );
    let (header, opening) = (w.header.clone(), again.clone());
    let open = move || Archiver::open(opening.clone(), "", &header, root, kind.clone());
    let text = Arc::new(
        sim::text::Store::open_dir(
            &dir.join("log.text"),
            replica::ids::Minter::new(Scope([7; 16])),
        )
        .unwrap(),
    );
    // The world's log on the disk, as the world writes it: the archiver reads from it what it is not handed.
    let (mut log, _) = Log::open(FileStore::open(&dir.join("log")).unwrap(), EPOCH).unwrap();
    for p in &parts {
        log.append(p.clone()).unwrap();
    }
    log.wait_durable(parts.len() as u64).unwrap();
    // A window of 16 KiB: the parts past it stay in the log while the store is out.
    let (tx, rx) = channel();
    let handover = Handover::new(16 << 10);
    let feed = Feed {
        rx,
        handover: Arc::clone(&handover),
        log: LogReader {
            path: dir.join("log"),
            at: None,
        },
        based: false,
        base: 0,
        cut: 0,
        place: Place::default(),
        latest: None,
    };
    let (ship, _shipped) = channel();
    let mut off = Off {
        ship,
        to_ship: Handover::gauged(SHIP_WINDOW, &measures::SHIP_QUEUE),
        archive: Some(tx),
        handover: Arc::clone(&handover),
        parts: 0,
        based: false,
        archive_base: 0,
        mark: shipping::Mark::default(),
        floor: None,
        origin: None,
    };
    // Production's fault was on a write. The store refuses every write (503) while the world hands its parts over.
    s.refuse_writes(usize::MAX, 503, "");
    let h = archiving(open, feed, text, |_| {}, &[10, 20, 40], &[10]).expect("a thread");
    let largest = parts.iter().map(Vec::len).max().unwrap() as u64;
    let (mut most, mut in_log) = (0, 0);
    for (n, p) in parts.iter().enumerate() {
        off.take(n as u64, p, false);
        let state = handover.lock();
        most = most.max(state.queued_bytes);
        in_log = in_log.max(state.left.map_or(0, |(from, _)| state.end - from));
    }
    println!("in memory at most {most} B; in the log at most {in_log} records");
    assert!(
        most <= (16 << 10) + largest,
        "memory stays in the window: {most}"
    );
    assert!(
        in_log > 100,
        "the parts past the window wait in the log: {in_log}"
    );
    // The archiver reads on from the log and meets the store out: it says so, and waits. (The deadline only stops a
    // hung test.)
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !measures::ARCHIVE.is_behind() {
        assert!(
            std::time::Instant::now() < end,
            "the archiver meets the refusals"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!h.is_finished(), "it keeps trying");
    // The store answers again, then loses the answers to writes it did, and the archiver catches up from the log.
    s.refuse_writes(0, 503, "");
    s.fail_writes(40, Fail::Lost);
    drop(off);
    h.join()
        .unwrap()
        .expect("the archiver never stops on a store that does not answer");
    let state = handover.lock();
    assert_eq!(
        (state.queued, state.queued_bytes, state.left),
        (0, 0, None),
        "nothing is counted as waiting once all is taken"
    );
    for key in &expected {
        let want = memory.get(key).unwrap().unwrap().bytes;
        let got = again.get(key).unwrap();
        assert_eq!(got.map(|o| o.bytes), Some(want), "{key} lands");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The archivers of these tests share their one state in `health.json`, so one runs at a time.
static ONE_ARCHIVER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// #9833: a small world for its archiver: its parts, its log on the disk and, for a fork, its archive's base.
struct Staged {
    dir: PathBuf,
    header: Header,
    root: Id,
    kind: Name,
    base: Option<ArchiveBase>,
    parts: Vec<Vec<u8>>,
    log: Log<FileStore>,
}

/// Its archiver at work over a store: what hands it the parts, its store, how often it was opened, its thread.
struct AtWork {
    off: Off,
    again: Again,
    opens: Arc<std::sync::atomic::AtomicU64>,
    thread: std::thread::JoinHandle<Result<(), Refusal>>,
}

impl AtWork {
    fn opens(&self) -> u64 {
        self.opens.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Waits until `health.json` would say `behind` with a fault that holds `words`.
    fn behind(&self, words: &str) {
        until(&format!("the archiver is behind: {words}"), || {
            let said = measures::ARCHIVE.said();
            said.starts_with("{\"state\":\"behind\"") && said.contains(words)
        });
    }

    /// The world ends: the archiver takes what is left and closes, or has ended on its refusal.
    fn ends(self) -> (Again, Result<(), Refusal>) {
        drop(self.off);
        (
            self.again,
            self.thread.join().expect("no panic ends its thread"),
        )
    }
}

/// The deadline only stops a hung test.
fn until(what: &str, done: impl Fn() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !done() {
        let said = measures::ARCHIVE.said();
        assert!(std::time::Instant::now() < end, "{what}; it says {said}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

impl Staged {
    /// Small objects, so that a few minutes of the world close several.
    const TARGET: usize = 8 << 10;
    /// What of the parts waits in memory; the rest is left in the log.
    const WINDOW: u64 = 16 << 10;

    /// Nine minutes of world time, a tick each 3 s, all in its log.
    fn new(name: &str, fork: bool) -> Staged {
        Self::logging(name, fork, usize::MAX)
    }

    /// [`Staged::new`], only its first `most` parts in its log yet.
    fn logging(name: &str, fork: bool, most: usize) -> Staged {
        Self::living(name, fork, most, u64::MAX)
    }

    /// [`Staged::logging`], a life of the same world that goes another way from tick `alike` on.
    fn living(name: &str, fork: bool, most: usize, alike: u64) -> Staged {
        Self::paced(name, fork, most, alike, 60)
    }

    /// [`Staged::living`], `every` ticks of 50 ms between two that are told.
    fn paced(name: &str, fork: bool, most: usize, alike: u64, every: u64) -> Staged {
        use archive::script;
        use sim::checkpoint::{Blobs, Checkpoints};
        let dir = std::env::temp_dir().join(format!("{name}-{fork}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let made = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Vec<u8>>::new()));
        let logged = std::rc::Rc::clone(&made);
        let logger = Box::new(move |b: &[u8]| logged.borrow_mut().push(b.to_vec()));
        let mut w = script::world(1, 2, Some(logger));
        let base = fork.then(|| {
            let folder = dir.join("checkpoint");
            let mut kept = Checkpoints::open(&folder, 1 << 20, Blobs::default()).unwrap();
            let version = replica::ids::Version {
                lineage: w.header.lineage,
                zone: w.header.zone,
                epoch: w.header.epoch,
                sequence: w.tree.next(),
            };
            kept.take(&mut w.tree, version, 0, b"a fork").unwrap();
            kept.wait().unwrap();
            made.borrow_mut().clear();
            let bytes = std::fs::read(folder.join("ckpt-00000000000000000000")).unwrap();
            ArchiveBase::read(w.header.stored(), &bytes).unwrap()
        });
        for t in 0..180u64 {
            script::tick(&mut w, t * every, if t < alike { 2 } else { 3 }, 30 * 20);
        }
        let parts = made.borrow().clone();
        let most = most.min(parts.len());
        let (mut log, _) = Log::open(FileStore::open(&dir.join("log")).unwrap(), EPOCH).unwrap();
        for p in &parts[..most] {
            log.append(p.clone()).unwrap();
        }
        log.wait_durable(most as u64).unwrap();
        let node = w.tree.node(w.tree.root()).unwrap();
        Staged {
            root: node.id(),
            kind: node.kind().clone(),
            header: w.header.clone(),
            dir,
            base,
            parts,
            log,
        }
    }

    fn open<S: Store + Clone>(&self, store: S) -> Result<Archiver<S>, Refusal> {
        Self::opened(&self.base, &self.header, self.root, &self.kind, store)
    }

    fn opened<S: Store + Clone>(
        base: &Option<ArchiveBase>,
        header: &Header,
        root: Id,
        kind: &Name,
        store: S,
    ) -> Result<Archiver<S>, Refusal> {
        let mut a = match base {
            Some(base) => Archiver::open_based(store, "", base)?,
            None => Archiver::open(store, "", header, root, kind.clone())?,
        };
        a.packer.set_target(Self::TARGET);
        Ok(a)
    }

    /// Every key, with its bytes, that a store that always answers holds of the first `parts` parts.
    fn history(&self, parts: usize) -> BTreeMap<String, Vec<u8>> {
        let memory = directoryd::directory::store::Memory::default();
        let mut a = self.open(&memory).unwrap();
        for (n, p) in self.parts[..parts].iter().enumerate() {
            a.push(n as u64, p.clone()).unwrap();
        }
        a.flush().unwrap();
        let held = |key: String| {
            let bytes = memory.get(&key).unwrap().unwrap().bytes;
            (key, bytes)
        };
        memory.list("").unwrap().into_iter().map(held).collect()
    }

    /// The records, and their bytes, in the open object of an archiver that has taken every part.
    fn open_object(&self) -> (u64, u64) {
        let memory = directoryd::directory::store::Memory::default();
        let mut a = self.open(&memory).unwrap();
        for (n, p) in self.parts.iter().enumerate() {
            a.push(n as u64, p.clone()).unwrap();
        }
        a.packer.open_records()
    }

    /// The log cut at record `n` as the compactor cuts it: its writer gives the bytes back after its next sync.
    fn cut(&self, n: u64) {
        let mut reader = LogReader {
            path: self.dir.join("log"),
            at: None,
        };
        reader.batch(0, n).unwrap();
        let at = reader.at.unwrap();
        assert_eq!(at.record, n);
        let cut = sim::log::compact::Cut { at, note: n };
        let durable = self.log.durable_mark();
        let cut = sim::log::compact::prepare(&self.dir.join("log"), cut, durable.at());
        durable.compact(cut.unwrap().expect("a cut"));
    }

    /// A checkpoint of the world after its first `parts` parts, beside its log.
    fn checkpoint(&self, parts: usize) {
        use sim::checkpoint::{Blobs, Checkpoints, replay};
        let mut tree = replica::tree::Tree::start(self.root, self.kind.clone());
        replay(&mut tree, &self.header, &self.parts[..parts], 0).unwrap();
        let version = replica::ids::Version {
            lineage: self.header.lineage,
            zone: self.header.zone,
            epoch: self.header.epoch,
            sequence: tree.next(),
        };
        let folder = self.dir.join("checkpoints");
        let mut kept = Checkpoints::open(&folder, 1, Blobs::default()).unwrap();
        kept.take(&mut tree, version, parts as u64, b"").unwrap();
        kept.wait().unwrap();
    }

    /// The archiver's part of the store `s` under `name`.
    fn store(s: &directoryd::directory::stand_in::StandIn, name: &str) -> Under<Bucket> {
        let keys = |k: &str| match k {
            "AWS_ACCESS_KEY_ID" => directoryd::directory::stand_in::KEY_ID.to_owned(),
            "AWS_SECRET_ACCESS_KEY" => "stand-in-secret".to_owned(),
            _ => String::new(),
        };
        let bucket = supervisor::bucket::Bucket::parse(&format!("{}/{name}", s.url("souls")), keys)
            .unwrap()
            .for_world();
        Under {
            store: Shared(Arc::new(Patient::new(bucket.into()))),
            prefix: "h/w/".into(),
        }
    }

    /// The archiver at work under `name` in the store `s`, opened as a served world opens it.
    fn at_work(&self, s: &directoryd::directory::stand_in::StandIn, name: &str) -> AtWork {
        self.at_work_with(s, name, Box::new(|| Ok(())), |_| {})
    }

    /// [`Staged::at_work`], asking `ours` for the world's claim and telling `closed` how far its closed objects reach.
    fn at_work_with(
        &self,
        s: &directoryd::directory::stand_in::StandIn,
        name: &str,
        ours: directoryd::backup::May,
        closed: impl Fn(u64) + Send + 'static,
    ) -> AtWork {
        let again = Again::new(
            Self::store(s, name),
            self.dir.join(name).join("history"),
            self.header.stored().to_vec(),
        )
        .claimed(ours);
        std::fs::create_dir_all(self.dir.join(name)).unwrap();
        let opens = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let open = {
            let (again, opens) = (again.clone(), Arc::clone(&opens));
            let (base, header) = (self.base.clone(), self.header.clone());
            let (root, kind) = (self.root, self.kind.clone());
            let mut open = asking(again.clone(), move || {
                let a = Self::opened(&base, &header, root, &kind, again.clone())?;
                again.put("header", header.stored(), When::Absent)?;
                again.restore_public()?;
                Ok(a)
            });
            move || {
                let anew = opens.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0;
                BATCH_BYTES.set(4 << 10);
                // The count is the process's. A world started a second time is another process; here its archiver
                // opens beside the first one, whose open object is rightly counted.
                match measures::ARCHIVE_OPEN.now() {
                    left if anew && left != (0, 0) => Err(Refusal {
                        name: "test-open-object-left",
                        detail: format!("{left:?} counted between two archivers"),
                    }),
                    _ => open(),
                }
            }
        };
        let minter = replica::ids::Minter::new(Scope([7; 16]));
        let words = self.dir.join(name).join("log.text");
        let text = Arc::new(sim::text::Store::open_dir(&words, minter).unwrap());
        let (tx, rx) = channel();
        let handover = Handover::new(Self::WINDOW);
        let feed = Feed {
            rx,
            handover: Arc::clone(&handover),
            log: LogReader {
                path: self.dir.join("log"),
                at: None,
            },
            based: self.base.is_some(),
            base: 0,
            cut: 0,
            place: Place::default(),
            latest: Some(Latest {
                log: self.dir.join("log"),
                handover: Arc::clone(&handover),
                checkpoints: self.dir.join("checkpoints"),
                waits: std::time::Duration::ZERO,
                room: Room {
                    to_begin: staged_room,
                    to_go_on: staged_room,
                },
                end: self.parts.len() as u64,
                header: self.header.clone(),
                closed: Default::default(),
                kept: None,
                text: None,
            }),
        };
        let off = Off {
            ship: channel().0,
            to_ship: Handover::gauged(SHIP_WINDOW, &measures::SHIP_QUEUE),
            archive: Some(tx),
            handover,
            parts: 0,
            based: self.base.is_some(),
            archive_base: 0,
            mark: shipping::Mark::default(),
            floor: None,
            origin: None,
        };
        AtWork {
            off,
            again,
            opens,
            thread: archiving(open, feed, text, closed, &[5, 10], &[5, 10]).expect("a thread"),
        }
    }

    /// The store under `again` holds the history of every part, byte for byte, and of the private archive no key
    /// more.
    fn is_whole(&self, again: &Again, what: &str) {
        let expected = self.history(self.parts.len());
        for (key, bytes) in &expected {
            let got = again.store.get(key).unwrap().map(|o| o.bytes);
            assert!(got.as_ref() == Some(bytes), "{what}: {key} differs");
        }
        let private = |k: &String| k.starts_with("archive/");
        let held = again.store.list("").unwrap().into_iter().filter(private);
        let want = expected.into_keys().filter(private);
        assert_eq!(
            held.collect::<Vec<_>>(),
            want.collect::<Vec<_>>(),
            "{what}: the archive's keys"
        );
    }
}

/// #9833: a store that answers every call with 403 ends no archiver. While its open is refused it opens again after
/// a pause; once open, the refused write itself is tried again. The world hands its parts on meanwhile, and what
/// waits in memory stays in the window. `health.json` counts the faults and names the last. Once the store takes
/// them, it holds what one that always answered holds.
#[test]
fn i9833_a_store_that_refuses_for_a_while_is_written_whole_once_it_takes_them() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for fork in [false, true] {
        let world = Staged::new("archiver-refused", fork);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        s.refuse_reads(usize::MAX, 403, "");
        let mut work = world.at_work(&s, "w");
        until("it opens again", || work.opens() >= 3);
        work.behind("store-error");
        let largest = world.parts.iter().map(Vec::len).max().unwrap() as u64;
        let mut most = 0;
        for (n, p) in world.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
            most = most.max(work.off.handover.lock().queued_bytes);
        }
        assert!(most <= Staged::WINDOW + largest, "in memory: {most}");
        // Reads are answered now, and no object of the log is taken.
        s.refuse_writes(usize::MAX, 403, "/archive/obj");
        work.behind("/archive/obj");
        let opens = work.opens();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(
            work.opens(),
            opens,
            "the refused write alone is tried again"
        );
        s.refuse_writes(0, 403, "");
        let (again, ended) = work.ends();
        ended.expect("no refusal of the store ends it");
        world.is_whole(&again, "after the refusals");
        assert_eq!(measures::ARCHIVE.said(), "{\"state\":\"current\"}");
        let faults = measures::ARCHIVE_FAULTS.fields();
        assert!(faults.starts_with(",\"faults\":"), "{faults}");
        assert!(
            faults.contains("\"last_fault\":\"store-error: "),
            "{faults}"
        );
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #10267: the older copies of an open minute leave the store and the folder a minute after the index names a newer
/// one. A store that refuses to delete, or a claim that is not answered, keeps them for another minute, and the
/// saving goes on; the folder's index names only what is there all the while.
#[test]
fn i10267_older_copies_go_from_store_and_folder_and_a_refusal_stops_no_saving() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    for fork in [false, true] {
        let world = Staged::new("archiver-older", fork);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let public = world.dir.join("w").join("history");
        let silent = Arc::new(AtomicBool::new(false));
        let ours = {
            let silent = Arc::clone(&silent);
            move || match silent.load(SeqCst) {
                false => Ok(()),
                true => Err(Refusal {
                    name: "store-error",
                    detail: "staged: no answer".into(),
                }),
            }
        };
        let again = Again::new(
            Staged::store(&s, "w"),
            public.clone(),
            world.header.stored().to_vec(),
        )
        .claimed(Box::new(ours));
        std::fs::create_dir_all(world.dir.join("w")).unwrap();
        again
            .put("header", world.header.stored(), When::Absent)
            .unwrap();
        let mut a = world.open(again.clone()).unwrap();
        again.known().unwrap();
        // The bundles there and those the day's indexes name, the same in the store and in the folder.
        let there = || {
            let stored: std::collections::BTreeSet<String> = again
                .list("bundles/")
                .unwrap()
                .into_iter()
                .filter(|k| !k.ends_with("/index"))
                .collect();
            assert_eq!(stored, again.exported_bundles().into_iter().collect());
            let mut named = std::collections::BTreeSet::new();
            for key in again.list("bundles/").unwrap() {
                if key.ends_with("/index") {
                    let bytes = std::fs::read(public.join(&key)).unwrap();
                    let index = replica::history::DayIndex::read(&bytes).unwrap();
                    named.extend(index.bundles.into_iter().map(|(_, k, _)| k));
                }
            }
            assert!(named.is_subset(&stored), "the index names what is there");
            (stored, named)
        };
        let mut left = world.parts.iter().enumerate();
        let mut save = |a: &mut Archiver<Again>| {
            for (n, p) in left.by_ref().take(10) {
                a.push(n as u64, p.clone()).unwrap();
            }
            a.publish_open().unwrap();
        };
        let (began, mut kept) = (std::time::Instant::now(), false);
        let at = |s: u64| began + std::time::Duration::from_secs(s);
        (0..4).for_each(|_| save(&mut a));
        older_go(&mut a, at(0), &mut kept);
        let (stored, named) = there();
        let older = stored.len() - named.len();
        assert!(older >= 2, "fork {fork}: {older} older copies");
        older_go(&mut a, at(59), &mut kept);
        assert_eq!(there().0, stored, "a reader may still come for them");
        // The store refuses, then the claim's holder is not told.
        s.refuse_deletes(usize::MAX, 403, "/bundles/");
        older_go(&mut a, at(60), &mut kept);
        assert!(kept);
        assert_eq!(there().0, stored);
        save(&mut a);
        assert!(there().0.len() > stored.len(), "the saving goes on");
        s.refuse_deletes(0, 403, "");
        silent.store(true, SeqCst);
        older_go(&mut a, at(120), &mut kept);
        assert!(kept);
        assert!(there().0.is_superset(&stored));
        silent.store(false, SeqCst);
        older_go(&mut a, at(179), &mut kept);
        assert!(there().0.is_superset(&stored), "a minute later, not before");
        older_go(&mut a, at(240), &mut kept);
        assert!(!kept);
        let (stored, named) = there();
        assert_eq!(stored, named, "fork {fork}: only what the index names");
        assert_eq!(again.pending.before(), None, "no start copied here");
        assert!(again.pending.lock().failed.is_empty(), "nothing is pending");
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #10378: three hours of a world, a minute each: over its limit, the oldest hour but its first minute leaves the store
/// and the folder a minute after the index named it, a few at a time. Without a limit nothing goes. A store that
/// refuses the index, or a claim that is not answered, leaves all as it was, and the saving goes on. A folder that does
/// not take the index keeps the hour until it does. A start brings nothing back, and takes a ground's file that the
/// store no longer has out of the folder.
#[test]
fn i10378_an_hour_is_thinned_in_store_and_folder_and_a_start_brings_nothing_back() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    for fork in [false, true] {
        let world = Staged::paced("archiver-thinned", fork, usize::MAX, u64::MAX, 1200);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let public = world.dir.join("w").join("history");
        let silent = Arc::new(AtomicBool::new(false));
        let run = || {
            let silent = Arc::clone(&silent);
            let ours = move || match silent.load(SeqCst) {
                false => Ok(()),
                true => Err(Refusal {
                    name: "store-error",
                    detail: "staged: no answer".into(),
                }),
            };
            let store = Staged::store(&s, "w");
            Again::new(store, public.clone(), world.header.stored().to_vec())
                .claimed(Box::new(ours))
        };
        std::fs::create_dir_all(world.dir.join("w")).unwrap();
        let again = run();
        again
            .put("header", world.header.stored(), When::Absent)
            .unwrap();
        let start = |again: &Again| {
            let mut a = world.open(again.clone()).unwrap();
            again.known().unwrap();
            for (n, p) in world.parts.iter().enumerate() {
                a.push(n as u64, p.clone()).unwrap();
            }
            a.publish_open().unwrap();
            a
        };
        let mut a = start(&again);
        // The bundles there, the same in the store and in the folder, and those the folder's indexes name.
        let there = || {
            let mut stored = again.list("bundles/").unwrap();
            let indexes: Vec<String> = stored.extract_if(.., |k| k.ends_with("/index")).collect();
            let stored: std::collections::BTreeSet<String> = stored.into_iter().collect();
            let mut copies = again.exported_bundles();
            copies.retain(|k| !k.ends_with("/index.tmp")); // the full folder below
            assert_eq!(stored, copies.into_iter().collect());
            let mut named = std::collections::BTreeSet::new();
            for key in indexes {
                let bytes = std::fs::read(public.join(&key)).unwrap();
                let index = replica::history::DayIndex::read(&bytes).unwrap();
                named.extend(index.bundles.into_iter().map(|(_, k, _)| k));
            }
            assert!(named.is_subset(&stored), "the index names what is there");
            (stored, named)
        };
        let says = |what: &str| {
            let said = measures::HISTORY_KEPT.said();
            assert!(said.contains(what), "{what} in {said}");
        };
        let began = std::time::Instant::now();
        let at = |s: u64| began + std::time::Duration::from_secs(s);
        let (mut refused, mut kept) = (false, false);
        let all = there();
        assert_eq!(all.0.len(), 180, "fork {fork}: a minute each");
        thinned(&mut a, None, &mut refused);
        older_go(&mut a, at(0), &mut kept);
        assert_eq!(there(), all, "without a limit nothing goes");
        says("{\"minutes\":180,\"files\":0,\"bytes\":");
        says("\"most_bytes\":null,\"thinned_to_us\":null,\"over\":false}");

        silent.store(true, SeqCst);
        thinned(&mut a, Some(1), &mut refused);
        assert!(refused && again.put(archive::thin::KEPT, b"", When::Absent).is_err());
        assert!(again.get(archive::thin::KEPT).unwrap().is_none());
        silent.store(false, SeqCst);
        s.refuse_writes(usize::MAX, 403, "/bundles/");
        for _ in 0..2 {
            refused = false;
            thinned(&mut a, Some(1), &mut refused);
            assert!(refused, "the index is not written");
        }
        s.refuse_writes(0, 403, "");
        older_go(&mut a, at(0), &mut kept);
        older_go(&mut a, at(60), &mut kept);
        assert_eq!(there(), all, "refused, nothing goes");
        a.publish_open().unwrap();

        // The folder does not take the index (a full disk), and nothing writes that index again, as with a past
        // day's: the folder's readers go by the older one, so the hour stays until the newer one is copied again.
        let block = public.join("bundles/00000000/index.tmp");
        std::fs::create_dir(&block).unwrap();
        thinned(&mut a, Some(1), &mut refused);
        assert!(!refused);
        older_go(&mut a, at(100), &mut kept);
        older_go(&mut a, at(160), &mut kept);
        thinned(&mut a, Some(1), &mut refused);
        assert_eq!(there(), all, "fork {fork}: what the folder's index names");
        std::fs::remove_dir(&block).unwrap();
        older_go(&mut a, at(219), &mut kept);
        assert_eq!(there(), all, "fork {fork}: asked once a minute");
        older_go(&mut a, at(220), &mut kept);
        let (stored, mut named) = there();
        assert_eq!(stored, all.0, "a reader may still come for them");
        let hour = all.1.len() - named.len();
        assert!((55..60).contains(&hour), "fork {fork}: {hour} minutes go");
        older_go(&mut a, at(279), &mut kept);
        assert_eq!(there().0, all.0);
        older_go(&mut a, at(280), &mut kept);
        assert_eq!(there().0.len(), all.0.len() - archive::LET_GO_MOST);
        thinned(&mut a, Some(1), &mut refused);
        assert_eq!(there().1, named, "one hour is in hand at a time");
        (0..3).for_each(|_| older_go(&mut a, at(281), &mut kept));
        assert_eq!(there(), (named.clone(), named.clone()), "fork {fork}");
        thinned(&mut a, Some(1), &mut refused);
        assert_eq!(there().1, named, "the last whole hour stays");
        says("\"most_bytes\":1,\"thinned_to_us\":3600000000,\"over\":true}");
        assert!(!kept && again.pending.lock().failed.is_empty());
        drop(a);

        // A start: it copies what the store has, and makes no minute that the mark says is gone.
        let orphan = format!("{}1220{}", archive::GROUNDS, "0a".repeat(32));
        std::fs::create_dir_all(public.join(archive::GROUNDS)).unwrap();
        std::fs::write(public.join(&orphan), b"of a minute that is gone").unwrap();
        let next = run();
        let a = start(&next);
        next.restore_public().unwrap();
        assert_eq!(there(), (named.clone(), named.clone()), "fork {fork}");
        assert!(!public.join(&orphan).exists(), "the store has it no more");
        drop(a);
        // Nor does one in an empty folder, as after a restore: the mark lies in the store.
        let folder = world.dir.join("restored").join("history");
        std::fs::create_dir_all(world.dir.join("restored")).unwrap();
        let restored = Again::new(
            Staged::store(&s, "w"),
            folder,
            world.header.stored().to_vec(),
        );
        let a = start(&restored);
        restored.restore_public().unwrap();
        assert_eq!(there().0, named, "fork {fork}: restored");
        let copied: std::collections::BTreeSet<String> =
            restored.exported_bundles().into_iter().collect();
        assert_eq!(copied, named, "fork {fork}: restored");
        drop(a);
        // One removed between a start's list and its read, by the archiver that held the claim before, ends no start.
        let last = named.pop_last().unwrap();
        let folder = world.dir.join("passed").join("history");
        std::fs::create_dir_all(world.dir.join("passed")).unwrap();
        let store = Staged::store(&s, "w");
        let passed = Again::new(
            Staged::store(&s, "w"),
            folder.clone(),
            world.header.stored().to_vec(),
        );
        s.stall_reads(1, std::time::Duration::from_secs(1), &last);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                until("its first copy is there", || {
                    folder.join("bundles").exists()
                });
                store.delete(&last).unwrap();
            });
            passed.restore_public().unwrap();
        });
        let copied: std::collections::BTreeSet<String> =
            passed.exported_bundles().into_iter().collect();
        assert_eq!(copied, named, "fork {fork}: all but the one that went");
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #12168: a world starts again: until every part it had saved is taken, the day's index names what it named before
/// and says from when on it may not tell, also when the archiver ends meanwhile and begins anew; then it is whole.
#[test]
fn i12168_an_index_keeps_its_minutes_and_says_what_is_missing_until_a_start_is_through() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let world = Staged::new("archiver-started-again", false);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let public = world.dir.join("w").join("history");
    let index = || {
        let bytes = std::fs::read(public.join("bundles/00000000/index")).unwrap();
        replica::history::DayIndex::read(&bytes).unwrap()
    };
    let taken = |work: &AtWork| {
        until("it has taken what it was handed", || {
            let waits = work.off.handover.lock();
            let none = waits.queued == 0 && waits.left.is_none();
            none && measures::ARCHIVE.said() == "{\"state\":\"current\"}"
        });
    };
    let mut first = world.at_work(&s, "w");
    for (n, p) in world.parts.iter().enumerate() {
        first.off.take(n as u64, p, false);
    }
    first.ends().1.unwrap();
    let whole = index();
    assert!(whole.bundles.len() >= 8 && whole.unsure.is_empty());
    let last = whole.bundles.last().unwrap().0;

    let mut work = world.at_work(&s, "w");
    let hand = |work: &mut AtWork, parts: std::ops::Range<usize>| {
        for n in parts {
            work.off.take(n as u64, &world.parts[n], false);
        }
        taken(work);
    };
    // What the world had saved, a third at a time; the archiver ends in the second one. As it is written each time,
    // the index names every minute it named, and may not tell what came after the last.
    let third = world.parts.len() / 3;
    hand(&mut work, 0..third);
    until("the index says so", || index().unsure == [(last, None)]);
    assert_eq!(index().bundles, whole.bundles);
    STAGED_PANICS.lock().unwrap().insert(public.clone(), 0);
    hand(&mut work, third..2 * third);
    until("it began anew", || work.opens() == 2);
    taken(&work);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(index().unsure, [(last, None)], "it is not through yet");
    assert_eq!(index().bundles, whole.bundles);
    hand(&mut work, 2 * third..world.parts.len());
    assert_eq!(
        index().unsure,
        [(last, None)],
        "the world has not said that this is all"
    );
    work.off.handover.handed_to(540_000_000);
    until("it is through", || index().unsure.is_empty());
    let (again, ended) = work.ends();
    ended.unwrap();
    assert_eq!(index().bundles, whole.bundles);
    world.is_whole(&again, "started again");
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// #12168: a world that starts has made hardly anything of its past again, and the latest minutes are there all the same: they
/// come from its checkpoint, the older of two where the newer one lies in the last minute that was saved.
#[test]
#[allow(clippy::disallowed_methods)] // It waits for other threads.
fn i12168_the_latest_minutes_are_there_soon_after_a_start() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let world = Staged::new("archiver-latest", false);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let public = world.dir.join("w").join("history");
    let index = || {
        let bytes = std::fs::read(public.join("bundles/00000000/index")).unwrap();
        replica::history::DayIndex::read(&bytes).unwrap()
    };
    // It was stopped two thirds on, in the middle of a minute, and its log goes on.
    let (all, saved) = (world.parts.len(), world.parts.len() * 2 / 3);
    let mut first = world.at_work(&s, "w");
    for (n, p) in world.parts.iter().enumerate().take(saved) {
        first.off.take(n as u64, p, false);
    }
    first.ends().1.unwrap();
    let was = index();
    world.checkpoint(saved / 2);
    world.checkpoint(saved);

    let mut work = world.at_work(&s, "w");
    let mut taken = 0;
    // The day says only of the time from its newest minute's last change on that it may not tell of it.
    let whole = |now: &replica::history::DayIndex| {
        let last = now.bundles.last().map(|b| b.0);
        matches!(now.unsure[..], [(from, None)] if Some(from) > last)
    };
    while taken < all / 3 && (taken == 0 || !whole(&index())) {
        work.off.take(taken as u64, &world.parts[taken], false);
        taken += 1;
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let now = index();
    assert!(
        whole(&now),
        "after {taken} of {all} parts: {:?}",
        now.unsure
    );
    assert!(now.bundles.len() > was.bundles.len() + 2);
    for (_, key, _) in &now.bundles {
        assert!(public.join(key).is_file(), "{key} is named and there");
    }
    // And the end is that of a world that never stopped.
    for (n, p) in world.parts.iter().enumerate().skip(taken) {
        work.off.take(n as u64, p, false);
    }
    work.off.handover.handed_to(540_000_000);
    let (again, ended) = work.ends();
    ended.unwrap();
    // (Of the private archive, the stop closed an object early: its records lie in other objects, as after any stop.)
    for (key, bytes) in world.history(all) {
        let got = again.store.get(&key).unwrap().map(|o| o.bytes);
        assert!(key.starts_with("archive/") || got == Some(bytes), "{key}");
    }
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// The memory a [`Staged`] world's limits leave, bytes.
static STAGED_ROOM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

fn staged_room() -> Option<u64> {
    Some(STAGED_ROOM.load(std::sync::atomic::Ordering::SeqCst))
}

/// #12168: a copied world of Eden's size was ended by its memory limit half a minute after its start, by what makes the
/// latest minutes. Where the limit leaves no room for that it isn't begun, and it ends where the room gets short; the
/// history is the same in the end.
#[test]
#[allow(clippy::disallowed_methods)] // It waits for other threads.
fn i12168_the_latest_minutes_take_only_the_memory_that_is_left() {
    use std::sync::atomic::Ordering::SeqCst;
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let world = Staged::new("archiver-latest-room", false);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let at = world.dir.join("w/history/bundles/00000000/index");
    let named = || {
        let ix = replica::history::DayIndex::read(&std::fs::read(&at).unwrap()).unwrap();
        ix.bundles.len()
    };
    let (all, saved) = (world.parts.len(), world.parts.len() * 2 / 3);
    let mut first = world.at_work(&s, "w");
    for (n, p) in world.parts.iter().enumerate().take(saved) {
        first.off.take(n as u64, p, false);
    }
    first.ends().1.unwrap();
    let was = named();
    world.checkpoint(saved / 2);
    world.checkpoint(saved);

    // One that has begun lets go as soon as the room is short, and doesn't follow on.
    let short = Latest {
        log: world.dir.join("log"),
        handover: Handover::new(Staged::WINDOW),
        checkpoints: world.dir.join("checkpoints"),
        waits: std::time::Duration::ZERO,
        room: Room {
            to_begin: || None,
            to_go_on: || Some(FLOOR - 1),
        },
        end: all as u64,
        header: world.header.clone(),
        closed: Default::default(),
        kept: None,
        text: None,
    };
    let found = archive::live::Found {
        newest: i64::MAX,
        base: None,
    };
    let said = short.starts(found).expect("a checkpoint");
    let from = std::time::Instant::now();
    while said.recv().is_ok() {
        assert!(from.elapsed().as_secs() < 5, "it goes on without room");
    }

    // No room: after as many parts as the row above gives it, nothing new is there.
    STAGED_ROOM.store(0, SeqCst);
    let mut work = world.at_work(&s, "w");
    let few = all / 9;
    for (n, p) in world.parts.iter().enumerate().take(few) {
        work.off.take(n as u64, p, false);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(named(), was, "an edge began without room");
    // Room: it begins by itself.
    STAGED_ROOM.store(u64::MAX, SeqCst);
    let mut taken = few;
    while taken < saved && named() <= was + 2 {
        work.off.take(taken as u64, &world.parts[taken], false);
        taken += 1;
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(named() > was + 2, "after {taken} of {all} parts");
    // Short again: it ends, and the archiver goes on to the end that a world that never stopped comes to.
    STAGED_ROOM.store(FLOOR - 1, SeqCst);
    for (n, p) in world.parts.iter().enumerate().skip(taken) {
        work.off.take(n as u64, p, false);
    }
    work.off.handover.handed_to(540_000_000);
    let (again, ended) = work.ends();
    ended.unwrap();
    STAGED_ROOM.store(u64::MAX, SeqCst);
    for (key, bytes) in world.history(all) {
        let got = again.store.get(&key).unwrap().map(|o| o.bytes);
        assert!(key.starts_with("archive/") || got == Some(bytes), "{key}");
    }
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// #12168: a day's list as an engine left it that was stopped while it made its history again: cut short, and it says so
/// nowhere. From before the world listens, its store slow to answer, until the list is whole again no reading of it
/// has a minute it lacks told of as if nothing had happened then.
#[test]
fn i12168_no_list_passes_a_minute_over_from_before_the_world_listens() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let world = Staged::new("archiver-cut-list", false);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let public = world.dir.join("w").join("history");
    let at = public.join("bundles/00000000/index");
    let index = || replica::history::DayIndex::read(&std::fs::read(&at).unwrap()).unwrap();
    let pending = || std::fs::read_to_string(world.dir.join("w/history.pending")).unwrap();
    let mut first = world.at_work(&s, "w");
    for (n, p) in world.parts.iter().enumerate() {
        first.off.take(n as u64, p, false);
    }
    first.ends().1.unwrap();
    let whole = index();
    let mut cut = whole.clone();
    cut.bundles.truncate(3);
    let store = Staged::store(&s, "w");
    let key = "bundles/00000000/index";
    let etag = store.get(key).unwrap().unwrap().etag;
    let cut = cut.to_bytes().unwrap();
    store.put(key, &cut, When::Is(&etag)).unwrap();
    std::fs::write(&at, &cut).unwrap();

    // Every minute that it had and the list does not name, and the time between two.
    let told = |what: &str| {
        let now = index();
        for (start, ..) in &whole.bundles {
            let there = now.bundles.iter().any(|(named, ..)| named == start);
            let last = now.bundles.last().is_some_and(|(named, ..)| named == start);
            assert!(there || !now.tells_of(*start), "{what}: {start} is lost");
            assert!(!there || last || now.tells_of(*start), "{what}: {start}");
        }
        now
    };
    s.stall_calls(1, std::time::Duration::from_millis(1_500), "");
    let mut work = world.at_work(&s, "w");
    for _ in 0..20 {
        assert_eq!(told("as it starts").bundles.len(), 3);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let listed = pending().lines().any(|l| l == key);
    assert!(listed, "another build's start copies it");
    for (n, p) in world.parts.iter().enumerate() {
        work.off.take(n as u64, p, false);
        told("as it is made again");
    }
    work.off.handover.handed_to(540_000_000);
    until("it is whole", || told("to its end").unsure.is_empty());
    let (again, ended) = work.ends();
    ended.unwrap();
    assert_eq!(index().bundles, whole.bundles);
    for day in again.exported(|name| name == "index") {
        let copy = std::fs::read(public.join(&day)).unwrap();
        let stored = again.store.get(&day).unwrap().unwrap().bytes;
        assert!(copy == stored, "{day} is as the store has it");
    }
    assert!(again.pending.lock().failed.is_empty(), "and copied");
    assert!(again.unknown().lists.is_empty(), "each as the store has it");
    world.is_whole(&again, "started again");
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// #10008: a fork is started in a new folder, as after a restore, and its store has the minutes it makes again: they
/// are not sent, so they come into the folder only as the start copies the store's keys. No index there names a minute
/// before that one is there.
#[test]
fn i10008_an_index_waits_in_a_new_folder_for_the_minutes_it_names() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let world = Staged::new("archiver-new-folder", true);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let folder = |name: &str| {
        std::fs::create_dir_all(world.dir.join(name)).unwrap();
        let public = world.dir.join(name).join("history");
        Again::new(
            Staged::store(&s, "w"),
            public,
            world.header.stored().to_vec(),
        )
    };
    let mut a = world.open(folder("old")).unwrap();
    for (n, p) in world.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
    }
    a.flush().unwrap();
    let again = folder("new");
    // The minutes that the folder's indexes name, each of them there.
    let named = || {
        let mut named = 0;
        for key in again.list("bundles/").unwrap() {
            let Ok(bytes) = std::fs::read(again.public.join(&key)) else {
                continue;
            };
            if !key.ends_with("/index") {
                continue;
            }
            for (_, k, _) in replica::history::DayIndex::read(&bytes).unwrap().bundles {
                assert!(again.public.join(&k).exists(), "{key} names {k}");
                named += 1;
            }
        }
        named
    };
    let a = world.open(again.clone()).unwrap();
    assert!(a.shelf.found > 0, "the store had them");
    named();
    again.restore_public().unwrap();
    assert!(named() as u64 >= a.shelf.found, "all are there now");
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// #10267: a folder that cannot take a day's newer index keeps what its own index names, and the other older copies
/// go; once the newer one is placed, so does that one.
#[test]
fn a_folder_whose_index_is_behind_keeps_what_that_index_names() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let world = Staged::new("archiver-behind", false);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let public = world.dir.join("w").join("history");
    let again = Again::new(
        Staged::store(&s, "w"),
        public.clone(),
        world.header.stored().to_vec(),
    );
    std::fs::create_dir_all(world.dir.join("w")).unwrap();
    again
        .put("header", world.header.stored(), When::Absent)
        .unwrap();
    let mut a = world.open(again.clone()).unwrap();
    let indexes = || -> Vec<PathBuf> {
        let keys = again.list("bundles/").unwrap();
        let of = |k: &String| k.ends_with("/index").then(|| public.join(k));
        keys.iter().filter_map(of).collect()
    };
    let folder_names = || -> std::collections::BTreeSet<String> {
        let read =
            |p: &PathBuf| replica::history::DayIndex::read(&std::fs::read(p).unwrap()).unwrap();
        let rows = |p| read(p).bundles.into_iter().map(|(_, k, _)| k);
        indexes().iter().flat_map(rows).collect()
    };
    let there =
        || -> std::collections::BTreeSet<String> { again.exported_bundles().into_iter().collect() };
    let mut left = world.parts.iter().enumerate();
    let mut save = |a: &mut Archiver<Again>| {
        for (n, p) in left.by_ref().take(10) {
            a.push(n as u64, p.clone()).unwrap();
        }
        a.publish_open().unwrap();
    };
    let (began, mut kept) = (std::time::Instant::now(), false);
    let at = |s: u64| began + std::time::Duration::from_secs(s);
    (0..2).for_each(|_| save(&mut a));
    let named = folder_names();
    // No place for a newer index: a directory stands where each is written before it takes its name.
    let blocks: Vec<PathBuf> = indexes()
        .iter()
        .map(|p| p.with_file_name("index.tmp"))
        .collect();
    blocks.iter().for_each(|b| std::fs::create_dir(b).unwrap());
    (0..3).for_each(|_| save(&mut a));
    assert_eq!(folder_names(), named, "the folder's index is the older one");
    let before = there();
    older_go(&mut a, at(0), &mut kept);
    older_go(&mut a, at(60), &mut kept);
    assert!(there().len() < before.len(), "the others went");
    assert!(
        named.is_subset(&there()),
        "what the folder's index names is there"
    );
    blocks.iter().for_each(|b| std::fs::remove_dir(b).unwrap());
    save(&mut a);
    assert_ne!(folder_names(), named);
    older_go(&mut a, at(61), &mut kept);
    older_go(&mut a, at(121), &mut kept);
    assert_eq!(there(), folder_names(), "and only what it names now");
    assert!(!kept);
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// #9833: an archiver that panics begins anew, wherever it was: right before or right after any of its store calls,
/// with parts in its channel and others left in the log, and as it closes its history. The store holds what one
/// without a panic holds, byte for byte: no part is left out and none is there twice. What viewers read of a day never
/// ends sooner than it did, also while the archiver catches up.
#[test]
fn i9833_a_panic_at_any_store_call_leaves_nothing_out_and_nothing_twice() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for fork in [false, true] {
        let world = Staged::new("archiver-panics", fork);
        // The fork's last part closes its last object, so there is none left open.
        let open_object = world.open_object();
        assert_eq!(open_object.0 > 0, !fork, "open: {open_object:?}");
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        // The world's parts handed on, half of them while the archiver is at the first ones, with a panic staged at
        // the `early`th place from its start and at the `late`th once it has taken every part. How often it was
        // opened, and what was left of each count: none once it panicked there.
        let run = |name: &str, early: u64, late: u64| {
            let public = world.dir.join(name).join("history");
            let stage = |at| STAGED_PANICS.lock().unwrap().insert(public.clone(), at);
            stage(early);
            let mut work = world.at_work(&s, name);
            let half = world.parts.len() / 2;
            for (n, p) in world.parts.iter().enumerate() {
                if n == half {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                work.off.take(n as u64, p, false);
            }
            until("it has taken every part", || {
                let waits = work.off.handover.lock();
                let none = waits.queued == 0 && waits.left.is_none();
                none && measures::ARCHIVE.said() == "{\"state\":\"current\"}"
            });
            until("it counts its open object anew", || {
                measures::ARCHIVE_OPEN.now() == open_object
            });
            std::thread::sleep(std::time::Duration::from_millis(50));
            let early = stage(late);
            let opens = Arc::clone(&work.opens);
            let (again, ended) = work.ends();
            ended.expect("no panic ends it");
            assert_eq!(measures::ARCHIVE_OPEN.now(), (0, 0), "it went with it");
            world.is_whole(&again, &format!("fork {fork}, {name}"));
            let mut reached = BTreeMap::new();
            for (_, day, last) in INDEXES.lock().unwrap().iter().filter(|w| w.0 == public) {
                let before = reached.insert(day.clone(), *last).unwrap_or(-1);
                assert!(
                    *last >= before,
                    "{name}: {day} ends at {last}, after {before}"
                );
            }
            assert!(reached.values().any(|l| *l >= 420_000_000), "{reached:?}");
            assert_eq!(measures::ARCHIVE.said(), "{\"state\":\"current\"}");
            let late = STAGED_PANICS.lock().unwrap().remove(&public);
            (opens.load(std::sync::atomic::Ordering::SeqCst), early, late)
        };
        let (opens, early, late) = run("none", u64::MAX, u64::MAX);
        assert_eq!(opens, 1);
        let early = u64::MAX - early.expect("no panic");
        let late = u64::MAX - late.expect("no panic");
        println!("fork {fork}: {early} places before it has every part, {late} after");
        assert!(early > 20 && late > 8, "places: {early}, {late}");
        // How many parts come in one batch from the log varies, and with it a few of the first count's places: its
        // last quarter is left out.
        for k in 0..3 {
            let at = k * (early * 3 / 4) / 2;
            let (opens, left, _) = run(&format!("early-{at}"), at, u64::MAX);
            assert_eq!((opens, left), (2, None), "a panic at {at} of {early}");
        }
        for k in 0..2 {
            let at = k * (late * 3 / 4);
            let (opens, _, left) = run(&format!("late-{at}"), u64::MAX, at);
            assert_eq!((opens, left), (2, None), "a panic at {at} of {late}");
        }
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #9833: a world that starts with its store away and lives on meanwhile loses nothing. The real compactor looks at
/// its log every 2 s and cuts what every reader has passed: nothing while the archiver has closed no object. Once the
/// store is back it cuts only what closed objects hold, and the archive holds every part.
#[test]
fn i9833_a_start_with_the_store_away_keeps_the_whole_log_until_it_is_archived() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let mut world = Staged::logging("archiver-away", false, 0);
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    // It takes no write: first it does not answer them (503), then it refuses them.
    s.refuse_writes(usize::MAX, 503, "");
    let parts = Arc::new(crate::compactor::Parts::new(0));
    let reach = Arc::clone(&parts);
    let closed = move |n| reach.durable.store(n, std::sync::atomic::Ordering::Relaxed);
    let mut work = world.at_work_with(&s, "w", Box::new(|| Ok(())), closed);
    work.off.floor = Some(crate::compactor::Archive::Parts(Arc::clone(&parts)));
    let all = world.parts.clone();
    let checkpoints = world.dir.join("checkpoints");
    std::fs::create_dir_all(&checkpoints).unwrap();
    let newest = checkpoints.join(format!("ckpt-{:020}", all.len()));
    std::fs::write(newest, b"").unwrap();
    let floors = crate::compactor::Floors {
        checkpoints,
        stream: Arc::new(std::sync::atomic::AtomicU64::new(u64::MAX)),
        shipped: None,
        archive: Some(crate::compactor::Archive::Parts(Arc::clone(&parts))),
    };
    let log = world.dir.join("log");
    crate::compactor::spawn(log.clone(), world.log.durable_mark(), floors, 1);
    let cut = || sim::log::compact::read_cut(&log).unwrap();
    let mut lives = |n: usize| {
        world.log.append(all[n].clone()).unwrap();
        world.log.wait_durable(n as u64 + 1).unwrap();
        work.off.take(n as u64, &all[n], false);
    };
    // A place in the log the compactor may cut at, after each third.
    let look = crate::compactor::EVERY + std::time::Duration::from_millis(500);
    let third = all.len() / 3;
    (0..third).for_each(&mut lives);
    std::thread::sleep(look);
    s.refuse_writes(usize::MAX, 403, "");
    (third..2 * third).for_each(&mut lives);
    std::thread::sleep(look);
    assert!(cut().is_none(), "the log is cut, and nothing is archived");
    assert_eq!(parts.durable.load(std::sync::atomic::Ordering::Relaxed), 0);
    until("health.json says so", || {
        let said = measures::ARCHIVE.said();
        said.starts_with("{\"state\":\"behind\"") && said.contains("store-error: ")
    });
    s.refuse_writes(0, 403, "");
    until("its closed objects hold the first third", || {
        parts.durable.load(std::sync::atomic::Ordering::Relaxed) > third as u64
    });
    // The log's writer finishes a cut after its next sync.
    for n in 2 * third..all.len() {
        lives(n);
        std::thread::sleep(crate::compactor::EVERY / 25);
    }
    let at = cut().expect("the log is cut once it is archived");
    let held = parts.durable.load(std::sync::atomic::Ordering::Relaxed);
    assert!(at.note >= third as u64 && at.note <= held, "{at:?}: {held}");
    let (again, ended) = work.ends();
    ended.expect("the store is back");
    world.is_whole(&again, "after the store was away");
    let _ = std::fs::remove_dir_all(&world.dir);
}

/// #9833: a world that has run for long has a cut log. An archiver that begins anew over one takes what the log no
/// longer has from its closed objects, and the store holds the whole history.
#[test]
fn i9833_an_archiver_begins_anew_over_a_cut_log_and_ends_whole() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for fork in [false, true] {
        let all = Staged::new("archiver-cut", fork).parts;
        let (half, most) = (all.len() / 2, all.len() * 3 / 4);
        let mut world = Staged::logging("archiver-cut", fork, most);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let reach = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let durable = Arc::clone(&reach);
        let closed = move |n| durable.store(n, std::sync::atomic::Ordering::SeqCst);
        let mut work = world.at_work_with(&s, "w", Box::new(|| Ok(())), closed);
        for (n, p) in all[..most].iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        until("its closed objects hold the first half", || {
            reach.load(std::sync::atomic::Ordering::SeqCst) > half as u64
        });
        world.cut(half as u64);
        let public = world.dir.join("w").join("history");
        STAGED_PANICS.lock().unwrap().insert(public, 0);
        for (n, p) in all.iter().enumerate().skip(most) {
            world.log.append(p.clone()).unwrap();
            world.log.wait_durable(n as u64 + 1).unwrap();
            work.off.take(n as u64, p, false);
        }
        let given_back = world.log.durable_mark().compacted();
        assert!(matches!(given_back, Some(Ok(_))), "{given_back:?}");
        until("it begins anew", || work.opens() == 2);
        let opens = Arc::clone(&work.opens);
        let (again, ended) = work.ends();
        ended.expect("no panic ends it");
        assert_eq!(opens.load(std::sync::atomic::Ordering::SeqCst), 2);
        world.is_whole(&again, &format!("fork {fork}, over a cut log"));
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #9833: once another process holds the world's claim, this archiver never writes again: not the call the store
/// refused, and not after a pause as it begins anew. It stays stopped and says so.
#[test]
fn i9833_an_archiver_whose_claim_was_taken_meanwhile_never_writes_again() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    // Refused as it writes an object, once open; refused as it opens.
    for refused in ["/archive/obj", "/header"] {
        let world = Staged::new("archiver-claim", false);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        s.refuse_writes(usize::MAX, 403, refused);
        let taken = Arc::new(AtomicBool::new(false));
        let asked = Arc::clone(&taken);
        let ours = move || match asked.load(std::sync::atomic::Ordering::SeqCst) {
            false => Ok(()),
            true => Err(Refusal {
                name: worldd::backup_claim::TAKEN,
                detail: "staged".into(),
            }),
        };
        let mut work = world.at_work_with(&s, "w", Box::new(ours), |_| {});
        for (n, p) in world.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        work.behind(refused);
        taken.store(true, std::sync::atomic::Ordering::SeqCst);
        // It ends as it asks for the claim, before the store takes a write of it again.
        until(refused, || work.thread.is_finished());
        let left = s.paths();
        s.refuse_writes(0, 403, "");
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(
            s.paths(),
            left,
            "{refused}: nothing is written after the claim went"
        );
        let (_, ended) = work.ends();
        assert_eq!(ended.expect_err("it ends").name, "claim-taken", "{refused}");
        let said = measures::ARCHIVE.said();
        let want = "{\"state\":\"stopped\",\"fault\":\"claim-taken: ";
        assert!(said.starts_with(want), "{refused}: {said}");
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #9833: a world is started a second time while its first process still runs (a move, a restored copy): the second
/// holds the claim now. The first ends and would write its last piece; it writes nothing more into the private
/// archive, and the second's holds the whole history, whether it opened before the first ended or after.
#[test]
fn i9833_a_world_started_a_second_time_has_its_archive_to_itself() {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for (fork, together) in [(false, true), (true, false)] {
        let what = format!("fork {fork}, both open at once: {together}");
        let first = Staged::new("archiver-first", fork);
        let second = Staged::new("archiver-second", fork);
        assert!(first.parts == second.parts, "one world");
        let most = first.parts.len() * 3 / 4;
        // How far the closed objects reach once the first `most` parts are taken, and what is in the open one.
        let (closed, open) = {
            let memory = directoryd::directory::store::Memory::default();
            let mut a = first.open(&memory).unwrap();
            for (n, p) in first.parts[..most].iter().enumerate() {
                a.push(n as u64, p.clone()).unwrap();
            }
            (a.durable_cursor(), a.packer.open_records())
        };
        assert!(closed > 0 && closed < most as u64, "{closed} of {most}");
        assert!(open.0 > 0, "the first has a piece left to write");
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let taken = Arc::new(AtomicBool::new(false));
        let begins = |world: &Staged, ours: directoryd::backup::May| {
            let reach = Arc::new(AtomicU64::new(0));
            let told = Arc::clone(&reach);
            let mut work = world.at_work_with(&s, "w", ours, move |n| told.store(n, SeqCst));
            for (n, p) in world.parts[..most].iter().enumerate() {
                work.off.take(n as u64, p, false);
            }
            until("its closed objects reach as far", || {
                reach.load(SeqCst) == closed
            });
            // Nothing of the first is on its way any more when the claim is taken from it.
            until("it has taken every part", || {
                measures::ARCHIVE_OPEN.now() == open
            });
            work
        };
        let asked = Arc::clone(&taken);
        let ours = move || match asked.load(SeqCst) {
            false => Ok(()),
            true => Err(Refusal {
                name: worldd::backup_claim::TAKEN,
                detail: "staged".into(),
            }),
        };
        let old = begins(&first, Box::new(ours));
        taken.store(true, SeqCst);
        let private = || -> Vec<String> {
            let keys = s.paths().into_iter();
            keys.filter(|k| k.contains("/archive/")).collect()
        };
        let held = private();
        let new = together.then(|| begins(&second, Box::new(|| Ok(()))));
        let (_, ended) = old.ends();
        assert_eq!(ended.expect_err("it ends").name, "claim-taken", "{what}");
        assert_eq!(private(), held, "{what}: the first writes nothing more");
        let mut new = new.unwrap_or_else(|| begins(&second, Box::new(|| Ok(()))));
        for (n, p) in second.parts.iter().enumerate().skip(most) {
            new.off.take(n as u64, p, false);
        }
        let (again, ended) = new.ends();
        ended.expect("the second goes on");
        second.is_whole(&again, &what);
        let _ = std::fs::remove_dir_all(&first.dir);
        let _ = std::fs::remove_dir_all(&second.dir);
    }
}

/// #9833: the archive holds what another life of the world wrote after a start they share. The archiver finds it at
/// the first part that differs: it ends for good and `health.json` says so, nothing is added, and the compactor is
/// never told that those parts are archived, so the log keeps its own.
#[test]
fn i9833_an_archive_of_another_life_is_told_and_the_log_keeps_its_own() {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for fork in [false, true] {
        let other = Staged::new("archiver-other", fork);
        let own = Staged::living("archiver-own", fork, usize::MAX, 90);
        let both = other.parts.iter().zip(&own.parts);
        let shared = both.take_while(|(a, b)| a == b).count();
        assert!(shared > 0 && shared < own.parts.len(), "{shared}");
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let mut work = other.at_work(&s, "w");
        for (n, p) in other.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        work.ends().1.expect("the other life is archived");
        let private = || -> Vec<String> {
            let keys = s.paths().into_iter();
            keys.filter(|k| k.contains("/archive/")).collect()
        };
        let held = private();
        let reach = Arc::new(AtomicU64::new(0));
        let told = Arc::clone(&reach);
        let closed = move |n| {
            told.fetch_max(n, SeqCst);
        };
        let mut work = own.at_work_with(&s, "w", Box::new(|| Ok(())), closed);
        for (n, p) in own.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        until("it ends", || work.thread.is_finished());
        let e = work.ends().1.expect_err("it ends");
        let want = format!("record {shared} is archived with other bytes");
        assert_eq!((e.name, e.detail), ("archive-source-mismatch", want));
        let said = measures::ARCHIVE.said();
        let want = "{\"state\":\"stopped\",\"fault\":\"archive-source-mismatch: ";
        assert!(said.starts_with(want), "fork {fork}: {said}");
        assert_eq!(private(), held, "fork {fork}: nothing is added");
        let reach = reach.load(SeqCst);
        assert!(reach <= shared as u64, "fork {fork}: {reach} of {shared}");
        let _ = std::fs::remove_dir_all(&other.dir);
        let _ = std::fs::remove_dir_all(&own.dir);
    }
}

/// #9833: an archiver that begins anew before it has compared all that its closed objects hold goes on comparing where
/// it was: another life's archive is told as it is without a fault, wherever the panic came.
#[test]
fn i9833_an_archiver_that_begins_anew_compares_what_it_had_not_yet() {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let other = Staged::new("archiver-other-anew", true);
    let own = Staged::living("archiver-own-anew", true, usize::MAX, 90);
    let both = other.parts.iter().zip(&own.parts);
    let shared = both.take_while(|(a, b)| a == b).count();
    let archived = shared + 20;
    assert!(shared > 0 && archived < own.parts.len(), "{shared}");
    let mut panicked = 0;
    for k in 0..12 {
        let name = format!("w{k}");
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let mut work = other.at_work(&s, &name);
        for (n, p) in other.parts[..archived].iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        work.ends().1.expect("the other life is archived");
        // It asks for its claim as it begins anew: only once the world has handed on all its parts.
        let handed = Arc::new(AtomicBool::new(false));
        let ours = {
            let handed = Arc::clone(&handed);
            move || {
                until("all is handed on", || handed.load(SeqCst));
                Ok(())
            }
        };
        let reach = Arc::new(AtomicU64::new(0));
        let told = Arc::clone(&reach);
        let closed = move |n| {
            told.fetch_max(n, SeqCst);
        };
        let public = own.dir.join(&name).join("history");
        STAGED_PANICS.lock().unwrap().insert(public.clone(), k);
        let mut work = own.at_work_with(&s, &name, Box::new(ours), closed);
        for (n, p) in own.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        handed.store(true, SeqCst);
        until("it ends", || work.thread.is_finished());
        if STAGED_PANICS.lock().unwrap().remove(&public).is_none() {
            assert_eq!(work.opens(), 2, "{name}: it began anew");
            panicked += 1;
        }
        let e = work.ends().1.expect_err("it ends");
        let want = format!("record {shared} is archived with other bytes");
        assert_eq!(
            (e.name, e.detail),
            ("archive-source-mismatch", want),
            "{name}"
        );
        let reach = reach.load(SeqCst);
        assert!(reach <= shared as u64, "{name}: {reach} of {shared}");
    }
    assert!(panicked >= 4, "{panicked} panics before it was told");
    let _ = std::fs::remove_dir_all(&other.dir);
    let _ = std::fs::remove_dir_all(&own.dir);
}

/// #9833: a public file that is there with other bytes is written over only by the process that holds the claim.
#[test]
fn i9833_a_public_file_is_written_over_only_with_the_claim() {
    let dir = std::env::temp_dir().join(format!("archiver-over-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let again = |name: &str, ours: directoryd::backup::May| {
        Again::new(Staged::store(&s, "w"), dir.join(name), Vec::new()).claimed(ours)
    };
    let key = "history/everyone/counts/year/56";
    let [one, two, three] = [1, 2, 3].map(|year| {
        use replica::history::events::{Counts, Span};
        Counts::new(Span::Year(year)).to_bytes().unwrap()
    });
    let holds = again("holds", Box::new(|| Ok(())));
    holds.put(key, &one, When::Absent).unwrap();
    holds.put(key, &two, When::Absent).unwrap();
    let ours = || {
        Err(Refusal {
            name: worldd::backup_claim::TAKEN,
            detail: "staged".into(),
        })
    };
    let lost = again("lost", Box::new(ours));
    let refused = lost.put(key, &three, When::Absent).unwrap_err();
    assert_eq!(refused.name, "claim-taken");
    let there = holds.get(key).unwrap().unwrap().bytes;
    assert_eq!(there, two, "only the one that holds the claim");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9833: a store that does not say whose the claim is stops neither the world nor the archiver: nothing is written
/// into the private archive meanwhile, the same call is tried again, and once the store says so it holds everything.
#[test]
fn i9833_an_archiver_that_cannot_ask_for_its_claim_writes_nothing_and_goes_on_later() {
    use std::sync::atomic::Ordering::SeqCst;
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for fork in [false, true] {
        let world = Staged::new("archiver-unasked", fork);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let (silent, open) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let (asked, opened) = (Arc::clone(&silent), Arc::clone(&open));
        let ours = move || match asked.load(SeqCst) {
            false => Ok(()),
            true => Err(Refusal {
                name: "store-error",
                detail: "staged: no answer".into(),
            }),
        };
        let told = move |_| opened.store(true, SeqCst);
        let mut work = world.at_work_with(&s, "w", Box::new(ours), told);
        until("it is open", || open.load(SeqCst));
        silent.store(true, SeqCst);
        let private = || -> Vec<String> {
            let keys = s.paths().into_iter();
            keys.filter(|k| k.contains("/archive/")).collect()
        };
        let held = private();
        for (n, p) in world.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        work.behind("staged: no answer");
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(private(), held, "fork {fork}: nothing is written unasked");
        silent.store(false, SeqCst);
        let opens = Arc::clone(&work.opens);
        let (again, ended) = work.ends();
        ended.expect("it goes on");
        assert_eq!(opens.load(SeqCst), 1, "fork {fork}: the call alone waited");
        world.is_whole(&again, &format!("fork {fork}, unasked for a while"));
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #9833: a history that does not fit together stays stopped, also when the archiver finds it as it begins anew
/// after a fault that passes: a closed object is missing, or the log starts after the closed objects end. It is not
/// opened again, `health.json` says why, and nothing is written past the hole.
#[test]
fn i9833_a_history_with_a_hole_stays_stopped_and_nothing_is_written_past_it() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    for (fork, lost, name) in [
        (false, "an object", "archive-missing"),
        (true, "an object", "archive-missing"),
        (false, "parts", "archive-gap"),
        (true, "parts", "archive-gap"),
    ] {
        let what = format!("fork {fork}, {lost}");
        let world = Staged::new("archiver-hole", fork);
        let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
        let all = world.parts.len();
        world.cut(all as u64 / 2);
        // The archive of a run before this one: every part, or a quarter of them, where the log has the last half.
        let before = world.history(if lost == "parts" { all / 4 } else { all });
        s.refuse_reads(1, 403, "/archive/head");
        let store = {
            // Only its store, to write what the run before left there.
            let idle = Staged::store(&s, "w");
            for (key, bytes) in &before {
                idle.put(key, bytes, When::Absent).unwrap();
            }
            idle
        };
        if lost == "an object" {
            let first = before.keys().find(|k| k.starts_with("archive/obj/"));
            store.delete(first.expect("an object")).unwrap();
        }
        let held = || -> Vec<String> {
            let keys = store.list("").unwrap().into_iter();
            keys.filter(|k| k.starts_with("archive/")).collect()
        };
        let left = held();
        let mut work = world.at_work(&s, "w");
        work.off.parts = all as u64 / 2;
        for (n, p) in world.parts.iter().enumerate().skip(all / 2) {
            work.off.take(n as u64, p, false);
        }
        until(&what, || work.thread.is_finished());
        assert_eq!(work.opens(), 2, "{what}: once refused, once with the hole");
        let (_, ended) = work.ends();
        let e = ended.expect_err("it stays stopped");
        assert_eq!(e.name, name, "{what}: {}", e.detail);
        let said = measures::ARCHIVE.said();
        let want = format!("{{\"state\":\"stopped\",\"fault\":\"{name}: ");
        assert!(said.starts_with(&want), "{what}: {said}");
        assert_eq!(held(), left, "{what}: nothing is written past the hole");
        let _ = std::fs::remove_dir_all(&world.dir);
    }
}

/// #9833: the pauses grow while an archiver ends at the same place, and start again at the first one only once it has
/// published with the part that ended it: what it takes again before that place says nothing yet.
#[test]
fn i9833_the_pauses_start_again_only_past_the_place_where_it_ended() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let mut place = Place::default();
    (0..=4).for_each(|part| place.takes(part));
    // It ended twice as it took part 4, and began anew from part 0.
    (place.ended, place.at) = (2, 0);
    measures::ARCHIVE.behind("store-error: staged", 2, 0);
    place.published();
    (0..=3).for_each(|part| place.takes(part));
    place.published();
    assert_eq!(place.ended, 2, "part 4 is not passed");
    assert!(measures::ARCHIVE.is_behind());
    place.takes(4);
    place.published();
    assert_eq!(place.ended, 0);
    assert_eq!(measures::ARCHIVE.said(), "{\"state\":\"current\"}");
}

/// #9833: what begins anew and what stays stopped, by name; a name nobody has put here stays stopped.
#[test]
fn i9833_only_what_may_pass_begins_anew() {
    let anew = |name| {
        begins_anew(&Refusal {
            name,
            detail: String::new(),
        })
    };
    for name in [
        "store-unreachable",
        "store-error",
        "log-read",
        "log-io",
        "precondition-failed",
        "archiver-panicked",
    ] {
        assert!(anew(name), "{name}");
    }
    for name in [
        "archive-gap",
        "archive-missing",
        "archive-hash",
        "archive-crc",
        "archive-bad",
        "archive-base-mismatch",
        "archive-source-mismatch",
        "archive-written-otherwise",
        "archive-handover",
        "history-export",
        "log-cut-bad",
        "claim-taken",
        "a name nobody has thought of",
    ] {
        assert!(!anew(name), "{name}");
    }
}

/// #9769: a helper that panics is told of, and one that ends as it should, or on a refusal, is not.
#[test]
fn only_a_helper_that_panics_is_told_as_broken() {
    let (tx, rx) = channel();
    let tell = |n: u8| {
        let tx = tx.clone();
        move || tx.send(n).unwrap()
    };
    report("a helper", tell(1), std::thread::spawn(|| Ok(()))).expect("a thread");
    let refused = || -> Result<(), Refusal> {
        Err(Refusal {
            name: "planted",
            detail: String::new(),
        })
    };
    report("a helper", tell(2), std::thread::spawn(refused)).expect("a thread");
    let broken = || -> Result<(), Refusal> { panic!("planted") };
    report("a helper", tell(3), std::thread::spawn(broken)).expect("a thread");
    drop(tx);
    // Ends when each has been reported.
    assert_eq!(rx.iter().collect::<Vec<_>>(), [3]);
}

/// The parts left in the log are read from it a batch at a time, from its cut once it is compacted, with the bytes
/// the world wrote; a record before the cut is refused by name, never read as something else.
#[test]
fn the_archivers_log_reader_reads_on_from_a_compacted_log() {
    let dir = std::env::temp_dir().join(format!("archiver-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log");
    let records: Vec<Vec<u8>> = (0..50u8).map(|i| vec![i; 1000 + i as usize]).collect();
    let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
    for r in &records[..30] {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(30).unwrap();
    let mut reader = LogReader {
        path: path.clone(),
        at: None,
    };
    let (first, reached) = reader.batch(0, 10).unwrap();
    assert_eq!(reached, 10);
    assert_eq!(
        first,
        (0..10)
            .map(|n| (n, records[n as usize].clone()))
            .collect::<Vec<_>>()
    );
    // Compacted at record 10, then written on.
    let durable = log.durable_mark();
    let cut = sim::log::compact::Cut {
        at: reader.at.unwrap(),
        note: 0,
    };
    durable.compact(
        sim::log::compact::prepare(&path, cut, durable.at())
            .unwrap()
            .unwrap(),
    );
    for r in &records[30..] {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(50).unwrap();
    // The writer finishes the compaction just after its sync; the deadline only stops a hung test.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match durable.compacted() {
            Some(done) => break assert!(done.is_ok(), "compacted: {done:?}"),
            None => {
                assert!(std::time::Instant::now() < end, "the compaction finishes");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }
    let mut fresh = LogReader { path, at: None };
    let (rest, reached) = fresh.batch(10, 50).unwrap();
    assert_eq!(reached, 50);
    assert_eq!(
        rest,
        (10..50)
            .map(|n| (n, records[n as usize].clone()))
            .collect::<Vec<_>>()
    );
    // The first reader goes on from its own place, across the compaction.
    assert_eq!(reader.batch(10, 50).unwrap().0, rest);
    let mut early = LogReader {
        path: dir.join("log"),
        at: None,
    };
    assert_eq!(early.batch(5, 50).unwrap_err().name, "log-read");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #2803: the log a start reads from its checkpoint's place gives the readers before it (the stream, the shipper)
/// the same records from the disk, a batch at a time, from any record: from the place on without reading what is
/// before it, from before it out of the log's first record, and no further than the records there at the start.
#[test]
fn the_log_on_the_disk_gives_every_reader_the_records_a_whole_read_held() {
    use worldd::view_out::History;
    let dir = std::env::temp_dir().join(format!("on-disk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log");
    // Records over two batches, so a read crosses one; the first longer than a batch, as an import's is.
    let records: Vec<Vec<u8>> = (0..40u8)
        .map(|i| match i {
            0 => (0..LogReader::BATCH + 1000).map(|n| n as u8).collect(),
            _ => vec![i; (LogReader::BATCH / 16) + i as usize],
        })
        .collect();
    let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
    for r in &records[..25] {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(25).unwrap();
    let place = log.durable_at();
    for r in &records[25..] {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(40).unwrap();
    let store = log.close();
    // A start from the place holds only the records after it.
    let (log, found) = Log::open_at(store, EPOCH, Some(place)).unwrap();
    drop(log.close());
    assert_eq!((found.first, found.records.len()), (25, 15));
    let disk = OnDisk {
        path: path.clone(),
        first: 0,
        end: 38,
        at: Some(place),
        tail: None,
    };
    let read = |from: u64| {
        let mut out = Vec::new();
        disk.each_from(from, &mut |n, b| {
            out.push((n, b.to_vec()));
            Ok(true)
        })
        .unwrap();
        out
    };
    let want = |from: u64| {
        (from..38)
            .map(|n| (n, records[n as usize].clone()))
            .collect::<Vec<_>>()
    };
    for from in [0, 3, 24, 25, 30, 37, 38] {
        assert_eq!(read(from), want(from), "from record {from}");
    }
    // A reader that has what it needs stops the read.
    let mut seen = 0;
    disk.each_from(10, &mut |_, _| {
        seen += 1;
        Ok(seen < 3)
    })
    .unwrap();
    assert_eq!(seen, 3);
    // A log shorter than the start said is refused by name, never read as fewer records.
    let short = OnDisk { end: 41, ..disk };
    let e = short.each_from(30, &mut |_, _| Ok(true)).unwrap_err();
    assert_eq!(e.name, "log-read");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #2803 review: a record whose length or bytes were damaged is refused by name (`log-corrupt`), never read as the
/// log's end, whether the damage is inside a batch or the first record of one.
#[test]
fn a_damaged_record_is_refused_not_read_as_the_logs_end() {
    use sim::log::{At, HEAD_LEN, HEADER_LEN};
    use worldd::view_out::History;
    let dir = std::env::temp_dir().join(format!("damaged-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log");
    let records: Vec<Vec<u8>> = (0..30u8).map(|i| vec![i; 1000 + i as usize]).collect();
    let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
    for r in &records {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(30).unwrap();
    drop(log.close());
    // Record 12's place, and its length one byte longer than it is.
    let offset = HEADER_LEN
        + records[..12]
            .iter()
            .map(|r| HEAD_LEN + r.len())
            .sum::<usize>();
    let mut bytes = std::fs::read(&path).unwrap();
    let prev = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
    let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
    bytes[offset..offset + 4].copy_from_slice(&(len + 1).to_le_bytes());
    std::fs::write(&path, &bytes).unwrap();
    let disk = OnDisk {
        path: path.clone(),
        first: 0,
        end: 30,
        at: None,
        tail: None,
    };
    let e = disk.each_from(0, &mut |_, _| Ok(true)).unwrap_err();
    assert_eq!(e.name, "log-corrupt", "{e}");
    // The damaged record first in a batch, as a reader that stopped before it reads on.
    let mut reader = LogReader {
        path: path.clone(),
        at: Some(At {
            record: 12,
            offset: offset as u64,
            crc: prev,
        }),
    };
    let e = reader.batch(12, 30).unwrap_err();
    assert_eq!(e.name, "log-corrupt", "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The records of a test log: `n` of them, each of its own bytes and length.
fn stream_records(n: u64) -> Vec<Vec<u8>> {
    (0..n)
        .map(|i| vec![(i % 251) as u8; 600 + (i % 7) as usize * 100])
        .collect()
}

/// What the public stream's loop does with its channel and the log (`serve`): everything in the channel, then one
/// batch of what was left in the log. Each record must be the one after the last (as the stream's writer refuses
/// any other, `stream-source-gap`) with the bytes the world wrote. Whether anything was read.
fn stream_takes(
    rx: &Receiver<(u64, Vec<u8>)>,
    handover: &Handover,
    log: &mut LogReader,
    records: &[Vec<u8>],
    next: &mut u64,
) -> bool {
    let mut read = false;
    let mut push = |record: u64, bytes: &[u8]| {
        assert_eq!(record, *next, "each record follows the last");
        assert_eq!(bytes, records[record as usize], "record {record}'s bytes");
        *next += 1;
        Ok(())
    };
    while let Ok((record, bytes)) = rx.try_recv() {
        handover.took(bytes.len());
        push(record, &bytes).unwrap();
        read = true;
    }
    read | stream_from_log(handover, log, &mut push).unwrap()
}

/// #2803, the soak at 1,000 agents: a public stream slower than the world (its disk busy under its syncs) held
/// every record it had not written yet in memory, 32 MB a minute for the hour. Its channel now holds its window at
/// most; the records past it stay in the log, and the stream reads them from there, in order and none missed,
/// then is handed records again. A second time behind, it reads on from the place it kept.
#[test]
fn a_public_stream_behind_reads_from_the_log_what_its_window_did_not_hold() {
    let dir = std::env::temp_dir().join(format!("stream-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log");
    let records = stream_records(907);
    let largest = records.iter().map(Vec::len).max().unwrap() as u64;
    let window = 16 << 10;
    let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
    // Seven records are there at the start: the reader starts at the place they end, as `serve`'s does
    // (`OnDisk::tail`), and never reads them.
    for r in &records[..7] {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(7).unwrap();
    let handover = Handover::gauged(window, &measures::STREAM_QUEUE);
    let (tx, rx) = channel();
    let mut reader = LogReader {
        path: path.clone(),
        at: Some(log.durable_at()),
    };
    assert_eq!(reader.at.unwrap().record, 7);
    let mut next = 7u64;
    // The world writes on while the stream takes nothing, three times; between them the stream catches up.
    for stretch in [7..407u64, 407..417, 417..907] {
        let mut most = 0;
        for n in stretch.clone() {
            log.append(records[n as usize].clone()).unwrap();
            log.wait_durable(n + 1).unwrap();
            handover.hand(&tx, n, n, records[n as usize].clone());
            most = most.max(handover.lock().queued_bytes);
        }
        assert!(
            most <= window + largest,
            "memory stays in the window: {most}"
        );
        let h = handover.lock();
        let in_log = h.left.map_or(0, |(from, _)| h.end - from);
        drop(h);
        if stretch.end - stretch.start > 100 {
            assert!(
                in_log > 300,
                "the records past the window wait in the log: {in_log}"
            );
        } else {
            assert_eq!(in_log, 0, "a stream that keeps up is handed every record");
        }
        while stream_takes(&rx, &handover, &mut reader, &records, &mut next) {}
        assert_eq!(next, stretch.end, "every record so far, in order");
        let h = handover.lock();
        assert_eq!(
            (h.queued, h.queued_bytes, h.left),
            (0, 0, None),
            "nothing waits once all is taken"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same with the world and the stream each on its own thread, the stream slower by spells: whichever way the
/// two interleave, the stream takes every record once, in order.
#[test]
fn a_public_stream_takes_every_record_in_order_however_the_two_threads_interleave() {
    let dir = std::env::temp_dir().join(format!("stream-threads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log");
    let records = Arc::new(stream_records(3000));
    let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
    let handover = Handover::gauged(8 << 10, &measures::STREAM_QUEUE);
    let (tx, rx) = channel();
    let (handed, written) = (Arc::clone(&handover), Arc::clone(&records));
    let world = std::thread::spawn(move || {
        for (n, r) in written.iter().enumerate() {
            let n = n as u64;
            log.append(r.clone()).unwrap();
            // Several records a sync, as a tick's batch is.
            if n % 3 == 2 || n + 1 == written.len() as u64 {
                log.wait_durable(n + 1).unwrap();
                for k in n - n % 3..=n {
                    handed.hand(&tx, k, k, written[k as usize].clone());
                }
            }
        }
    });
    let mut reader = LogReader { path, at: None };
    let mut next = 0u64;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    // The stream starts late: the window is full and records are left in the log before it takes its first.
    while handover.lock().left.is_none() {
        assert!(std::time::Instant::now() < end, "the window fills");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    while next < records.len() as u64 {
        assert!(
            std::time::Instant::now() < end,
            "the stream reaches the end: {next}"
        );
        let before = next;
        if !stream_takes(&rx, &handover, &mut reader, &records, &mut next) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        // Slower by spells: a pause every few hundred records lets the window fill again.
        if next / 400 != before / 400 {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    world.join().unwrap();
    assert!(!stream_takes(
        &rx,
        &handover,
        &mut reader,
        &records,
        &mut next
    ));
    let h = handover.lock();
    assert_eq!((h.queued, h.queued_bytes, h.left), (0, 0, None));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #6893: the stream is told how far the world got only once it has taken every record handed: never while one is
/// in the channel or left in the log, and never before the hander says.
#[test]
fn taken_to_waits_for_every_record_handed() {
    let handover = Handover::gauged(4, &measures::STREAM_QUEUE);
    let (tx, rx) = channel();
    assert_eq!(handover.taken_to(), None, "the hander has said nothing");
    handover.hand(&tx, 7, 7, b"one".to_vec());
    handover.handed_to(1_000);
    assert_eq!(handover.taken_to(), None, "a record is in the channel");
    let (_, bytes) = rx.try_recv().unwrap();
    handover.took(bytes.len());
    assert_eq!(handover.taken_to(), Some(1_000));
    handover.hand(&tx, 8, 8, b"two".to_vec());
    handover.hand(&tx, 9, 9, b"three".to_vec());
    handover.handed_to(2_000);
    assert_eq!(
        handover.lock().left,
        Some((9, 9)),
        "the second is left in the log"
    );
    let (_, bytes) = rx.try_recv().unwrap();
    handover.took(bytes.len());
    assert_eq!(handover.taken_to(), None, "one is still left in the log");
    handover.read_to(10, 10).unwrap();
    assert_eq!(handover.taken_to(), Some(2_000), "all taken");
    handover.handed_to(1_500);
    assert_eq!(handover.taken_to(), Some(2_000), "never back");
}

/// A record sent and not yet taken comes before the records left in the log: nothing is read from the log until
/// the channel's are taken, even when the reader found its channel empty a moment before.
#[test]
fn nothing_is_read_from_the_log_while_a_record_sent_is_not_taken() {
    let handover = Handover::gauged(4, &measures::STREAM_QUEUE);
    let (tx, rx) = channel();
    handover.hand(&tx, 7, 7, b"one".to_vec());
    handover.hand(&tx, 8, 8, b"two".to_vec());
    assert_eq!(
        handover.lock().left,
        Some((8, 8)),
        "the second is left in the log"
    );
    assert_eq!(handover.left(), None, "the first is not taken yet");
    let (record, bytes) = rx.try_recv().unwrap();
    handover.took(bytes.len());
    assert_eq!((record, bytes.as_slice()), (7, &b"one"[..]));
    assert_eq!(handover.left(), Some((8, 8, 9)));
}

/// A reader's kept place that the log has since been compacted past is in the compacted log's hole: the next batch
/// reads from the cut, not from zeros (the archiver or the stream behind again after hours of keeping up).
#[test]
fn a_log_reader_whose_place_was_compacted_past_reads_from_the_cut() {
    let dir = std::env::temp_dir().join(format!("reader-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log");
    let records = stream_records(60);
    let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
    for r in &records {
        log.append(r.clone()).unwrap();
    }
    log.wait_durable(60).unwrap();
    // The reader's place is record 5; the log is then compacted at record 20.
    let mut reader = LogReader {
        path: path.clone(),
        at: None,
    };
    assert_eq!(reader.batch(0, 5).unwrap().1, 5);
    let mut to_cut = LogReader {
        path: path.clone(),
        at: None,
    };
    assert_eq!(to_cut.batch(0, 20).unwrap().1, 20);
    let durable = log.durable_mark();
    let cut = sim::log::compact::Cut {
        at: to_cut.at.unwrap(),
        note: 0,
    };
    durable.compact(
        sim::log::compact::prepare(&path, cut, durable.at())
            .unwrap()
            .unwrap(),
    );
    // The writer finishes the compaction after its next sync; the deadline only stops a hung test.
    log.append(vec![9; 100]).unwrap();
    log.wait_durable(61).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match durable.compacted() {
            Some(done) => break assert!(done.is_ok(), "compacted: {done:?}"),
            None => {
                assert!(std::time::Instant::now() < end, "the compaction finishes");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }
    let (rest, reached) = reader.batch(25, 60).unwrap();
    assert_eq!(reached, 60);
    assert_eq!(
        rest,
        (25..60)
            .map(|n| (n, records[n as usize].clone()))
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10474: what waits for a shipper that takes nothing stays in its window, the rest in the log. It is then given
/// every record from its claim's first on, once and in order, and is told of the end only once the world has ended
/// and all is given. What is left in the log before its claim's first is not read: the compactor may have dropped
/// it.
#[test]
fn i10474_a_shipper_behind_reads_from_the_log_what_its_window_did_not_hold() {
    use worldd::shipping::{Next, Records as _};
    let records = stream_records(940);
    let window = 16 << 10;
    for claimed in [0u64, 400, 899, 900] {
        let dir =
            std::env::temp_dir().join(format!("ship-window-{claimed}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("log");
        let (mut log, _) = Log::open(FileStore::open(&path).unwrap(), EPOCH).unwrap();
        let to_ship = Handover::gauged(window, &measures::SHIP_QUEUE);
        let (tx, rx) = channel();
        for r in &records[..900] {
            log.append(r.clone()).unwrap();
        }
        log.wait_durable(900).unwrap();
        for (n, r) in records[..900].iter().enumerate() {
            to_ship.hand(&tx, n as u64, n as u64, r.clone());
            let waits = to_ship.lock().queued_bytes;
            assert!(waits <= window, "memory stays in the window: {waits}");
        }
        let queued = to_ship.lock().queued;
        assert!(
            queued < 30,
            "{queued} records of 600 bytes or more in the window"
        );
        assert_eq!(to_ship.lock().left, Some((queued, queued)));
        if claimed > 0 {
            // The compactor drops what its claim already holds, before the shipper reads.
            let mut to_cut = LogReader {
                path: path.clone(),
                at: None,
            };
            assert_eq!(to_cut.batch(0, claimed).unwrap().1, claimed);
            let durable = log.durable_mark();
            let cut = sim::log::compact::Cut {
                at: to_cut.at.unwrap(),
                note: 0,
            };
            let to = sim::log::compact::prepare(&path, cut, durable.at()).unwrap();
            durable.compact(to.unwrap());
            log.append(records[900].clone()).unwrap();
            log.wait_durable(901).unwrap();
            let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while durable.compacted().is_none() {
                assert!(std::time::Instant::now() < end, "the compaction finishes");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        } else {
            log.append(records[900].clone()).unwrap();
        }
        for r in &records[901..] {
            log.append(r.clone()).unwrap();
        }
        log.wait_durable(940).unwrap();
        let mut feed = ShipFeed {
            rx,
            handover: Arc::clone(&to_ship),
            log: LogReader { path, at: None },
            read: Default::default(),
            from: claimed,
            over: Default::default(),
            fault: None,
        };
        let mut given = Vec::new();
        let mut take = |feed: &mut ShipFeed| loop {
            match feed.next(std::time::Duration::ZERO) {
                Next::Record(item) => given.push((item.record, item.bytes)),
                Next::Nothing => return false,
                Next::Ended => return true,
            }
        };
        assert!(!take(&mut feed), "the world goes on");
        assert_eq!(feed.fault, None);
        {
            let h = to_ship.lock();
            assert_eq!((h.queued, h.queued_bytes, h.left), (0, 0, None));
        }
        // It has caught up: it is handed records again. The world then ends with some left in the log.
        for n in 900..940 {
            to_ship.hand(&tx, n, n, records[n as usize].clone());
        }
        {
            let h = to_ship.lock();
            assert!(h.queued > 0 && h.left.is_some(), "some of both");
        }
        drop(tx);
        assert!(take(&mut feed), "the world has ended");
        let want: Vec<Numbered> = (0..queued)
            .chain(claimed.max(queued)..940)
            .map(|n| (n, records[n as usize].clone()))
            .collect();
        assert!(
            given == want,
            "from record {claimed}: {} given",
            given.len()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A part handed to an archiver that is gone is not counted as waiting.
#[test]
fn a_part_the_channel_refuses_is_not_counted_as_queued() {
    let handover = Handover::new(1 << 20);
    let (tx, rx) = channel();
    handover.hand(&tx, 0, 0, b"one");
    drop(rx);
    handover.hand(&tx, 1, 1, b"two");
    let h = handover.lock();
    assert_eq!((h.queued, h.queued_bytes, h.end, h.next), (1, 3, 2, 2));
}

/// Eden, 25 Nov: a day's event index was a file in the public mirror, and an hour of that day split off (V4, 1,000
/// events or more) wanted the same path as a directory, which ended the process. Both are exported now: the day's
/// index moves into the day's directory as `day` (the origin serves it at the day's URL), in either order. A copy
/// that cannot be placed is skipped, counted and logged once; bytes that fail their check still stop the start.
#[test]
fn a_day_index_and_its_split_hour_never_end_the_world() {
    use directoryd::directory::store::Store;
    use replica::history::events::{Counts, EventIndex, Span, events_key};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("split-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let public = dir.join("public");
    let adapter = Again::new(
        Under {
            store: bucket.clone(),
            prefix: "w/".into(),
        },
        public.clone(),
        header.stored().to_vec(),
    );
    let (day, hour) = (20781, 5);
    let day_bytes = EventIndex {
        day,
        hour: None,
        split: vec![hour],
        rows: Vec::new(),
    }
    .to_bytes()
    .unwrap();
    let hour_bytes = EventIndex {
        day,
        hour: Some(hour),
        split: Vec::new(),
        rows: Vec::new(),
    }
    .to_bytes()
    .unwrap();
    let (day_key, hour_key) = (events_key(day, None), events_key(day, Some(hour)));
    // Eden's mirror: the day's index placed as a file before its hour split off (the folder store here cannot hold
    // both keys either, so that state is set by hand; the bucket behind a world is an object store).
    std::fs::create_dir_all(public.join(&day_key).parent().unwrap()).unwrap();
    std::fs::write(public.join(&day_key), &day_bytes).unwrap();
    adapter.put(&hour_key, &hour_bytes, When::Absent).unwrap();
    assert_eq!(std::fs::read(public.join(&hour_key)).unwrap(), hour_bytes);
    assert_eq!(
        std::fs::read(public.join(&day_key).join("day")).unwrap(),
        day_bytes
    );
    assert!(!public.join(&day_key).with_extension("tmp").exists());
    // Later writes of the day's index land beside its hours.
    let later = EventIndex {
        day,
        hour: None,
        split: vec![hour, hour + 1],
        rows: Vec::new(),
    }
    .to_bytes()
    .unwrap();
    adapter.mirror(&day_key, &later).unwrap();
    assert_eq!(
        std::fs::read(public.join(&day_key).join("day")).unwrap(),
        later
    );
    // The other order: an hour first, then its day's index.
    let day2 = day + 1;
    let hour2 = EventIndex {
        day: day2,
        hour: Some(hour),
        split: Vec::new(),
        rows: Vec::new(),
    }
    .to_bytes()
    .unwrap();
    let day2_bytes = EventIndex {
        day: day2,
        hour: None,
        split: vec![hour],
        rows: Vec::new(),
    }
    .to_bytes()
    .unwrap();
    adapter
        .mirror(&events_key(day2, Some(hour)), &hour2)
        .unwrap();
    adapter
        .mirror(&events_key(day2, None), &day2_bytes)
        .unwrap();
    assert_eq!(
        std::fs::read(public.join(events_key(day2, None)).join("day")).unwrap(),
        day2_bytes
    );
    assert_eq!(
        std::fs::read(public.join(events_key(day2, Some(hour)))).unwrap(),
        hour2
    );
    // A copy that cannot be placed (here a file where a directory goes) is skipped: the write answers, and the
    // key is counted, held, and so logged once.
    let counts_key = "history/everyone/counts/day/00020781";
    std::fs::write(public.join("history/everyone/counts"), b"in the way").unwrap();
    let before = measures::HISTORY_EXPORT.count();
    let counts = Counts::new(Span::Day(day)).to_bytes().unwrap();
    adapter.put(counts_key, &counts, When::Absent).unwrap();
    assert!(measures::HISTORY_EXPORT.count() > before);
    assert!(!measures::HISTORY_EXPORT.fault(counts_key, "again"));
    adapter.restore_public().unwrap();
    // Bytes that fail their check are refused, in the running archiver and at a start: a corrupt archive stops.
    let corrupt = events_key(day + 2, None);
    let refused = adapter
        .put(&corrupt, b"not an index", When::Absent)
        .unwrap_err();
    assert_ne!(refused.name, "history-export");
    assert!(!public.join(&corrupt).exists());
    assert_eq!(adapter.restore_public().unwrap_err(), refused);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #8031: a key whose line is written stays listed until the copy of its newest write is placed: through a whole
/// write of the list by another key's copy (on the copier's thread) while its store write is under way, and
/// through the placing of its older bytes while a newer write of it is. A start after either still copies it.
#[test]
fn a_key_being_written_stays_listed_until_its_newest_copy_is_placed() {
    let dir = std::env::temp_dir().join(format!("pending-in-flight-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("history.pending");
    let listed = || Pending::open(path.clone()).before().unwrap();
    let p = Pending::open(path.clone());
    p.restored();
    // `k`'s line is written and its store write is under way; `j`'s copy is placed, and writes the list whole.
    let (j, k) = (p.begin("j"), p.begin("k"));
    p.lock().appended = PENDING_MOST + 1;
    p.placed("j", j);
    assert!(listed().contains("k"), "k stays listed: {:?}", listed());
    assert!(!listed().contains("j"));
    // A newer write of `k` begins; the copy of its older bytes is placed, and writes the list whole.
    let newer = p.begin("k");
    p.lock().appended = PENDING_MOST + 1;
    p.placed("k", k);
    assert!(listed().contains("k"), "k stays listed: {:?}", listed());
    // Its newest copy is placed: it is pending no more.
    p.lock().appended = PENDING_MOST + 1;
    p.placed("k", newer);
    assert!(listed().is_empty(), "{:?}", listed());
    // #8488: a start's copy of `k` handed with the write number it read, after the copier placed that write: it
    // is taken off the list too.
    p.failed("k");
    p.lock().appended = PENDING_MOST + 1;
    p.placed("k", newer);
    assert!(listed().is_empty(), "{:?}", listed());
    assert_eq!(p.before(), Some(Default::default()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #8031: a served world's public copies are placed on a thread of their own: each key's newest bytes, the key
/// listed as pending until they are placed, and the archiver's store writes never waiting for a copy.
#[test]
fn a_served_worlds_copies_are_placed_on_their_own_thread() {
    use replica::history::events::{EventIndex, events_key};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("copies-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = Under {
        store: bucket,
        prefix: "w/".into(),
    };
    let public = dir.join("history");
    let again = Again::new(under, public.clone(), header.stored().to_vec()).copying();
    assert!(again.copier.is_some(), "the copier's thread runs");
    again.put("header", header.stored(), When::Absent).unwrap();
    again.restore_public().unwrap();
    let key = events_key(20781, None);
    let index = |split: Vec<i64>| {
        EventIndex {
            day: 20781,
            hour: None,
            split,
            rows: Vec::new(),
        }
        .to_bytes()
        .unwrap()
    };
    for split in [vec![], vec![1], vec![1, 2]] {
        again.put(&key, &index(split), When::Absent).unwrap();
    }
    // The thread places the newest bytes, and the key is then pending no more.
    let newest = index(vec![1, 2]);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while (std::fs::read(public.join(&key)).ok().as_deref() != Some(&newest[..])
        || again.pending.before() != Some(Default::default()))
        && std::time::Instant::now() < end
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(std::fs::read(public.join(&key)).unwrap(), newest);
    assert_eq!(again.pending.before(), Some(Default::default()));
    assert_eq!(
        std::fs::read(public.join("header")).unwrap(),
        header.stored()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9795: behind a folder that does not keep up, the waiting copies keep at most so many bytes in memory: the rest wait
/// by name, and are read from the store at their turn. No key is lost, each copy is its newest bytes, and a key
/// deleted meanwhile leaves none.
#[test]
fn i9795_copies_behind_a_slow_folder_wait_in_bounded_memory() {
    use replica::history::events::{EventIndex, events_key};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("copies-limit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = Under {
        store: bucket,
        prefix: "w/".into(),
    };
    let public = dir.join("history");
    let mut again = Again::new(under, public.clone(), header.stored().to_vec());
    again.put("header", header.stored(), When::Absent).unwrap();
    again.restore_public().unwrap();
    let index = |day: i64, split: Vec<i64>| {
        EventIndex {
            day,
            hour: None,
            split,
            rows: Vec::new(),
        }
        .to_bytes()
        .unwrap()
    };
    let days = 20_000..20_040;
    let most = 3 * index(days.start, vec![1, 2]).len() as u64;
    // The folder stands still: copies are handed and none is placed.
    let copier = Arc::new(Copier::new(most));
    again.copier = Some(Arc::clone(&copier));
    for split in [vec![1], vec![1, 2]] {
        for day in days.clone() {
            let bytes = index(day, split.clone());
            again
                .put(&events_key(day, None), &bytes, When::Absent)
                .unwrap();
            let w = copier.lock();
            assert!(w.held <= most, "{} bytes of at most {most}", w.held);
            assert_eq!(w.order.len(), w.copy.len(), "each key once");
        }
    }
    again.delete(&events_key(days.start, None)).unwrap();
    let last = events_key(days.end - 1, None);
    again.delete(&last).unwrap();
    {
        let w = copier.lock();
        assert_eq!(w.order.len(), days.clone().count());
        assert!(w.in_store > 30, "{} wait by name", w.in_store);
    }
    // It goes on: every key's copy is its newest bytes.
    let placer = again.clone();
    std::thread::spawn(move || placer.copies(&copier));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while again.pending.before() != Some(Default::default()) && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(again.pending.before(), Some(Default::default()));
    for day in days.start + 1..days.end - 1 {
        let copy = std::fs::read(public.join(events_key(day, None))).unwrap();
        assert_eq!(copy, index(day, vec![1, 2]), "day {day}");
    }
    assert!(!public.join(events_key(days.start, None)).exists());
    assert!(!public.join(last).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10197: files of a large ground that the folder did not take (a full disk; here a file where their directory goes)
/// are copied again as the day's index is written, a few at a time, so a running world's folder has them without a
/// start; on the copies' thread and without one.
#[test]
fn i10197_ground_files_the_folder_did_not_take_are_copied_again() {
    use replica::history::DayIndex;
    use replica::ids::{Hash, Purpose};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("grounds-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for own_thread in [false, true] {
        let bucket = Shared(Arc::new(Patient::new(
            supervisor::bucket::Bucket::parse(
                &format!("folder:{}", dir.join("store").display()),
                |_| String::new(),
            )
            .unwrap()
            .into(),
        )));
        let under = Under {
            store: bucket,
            prefix: format!("w{own_thread}/"),
        };
        let public = dir.join(format!("history-{own_thread}"));
        let mut again = Again::new(under, public.clone(), header.stored().to_vec());
        again.put("header", header.stored(), When::Absent).unwrap();
        again.restore_public().unwrap();
        let copier = Arc::new(Copier::new(1 << 20));
        if own_thread {
            again.copier = Some(Arc::clone(&copier));
        }
        // The thread's work, done here as far as it goes.
        let copies = || while again.place_first(&copier) {};
        // The day's index as a publish writes it: a new window each time.
        let mut index = DayIndex::default();
        let mut publish = || {
            let start = index.bundles.len() as i64 * 60;
            let key = format!("bundles/00000000/{start:020}");
            index.bundles.push((start, key, [0; 32]));
            let bytes = index.to_bytes().unwrap();
            again
                .put("bundles/00000000/index", &bytes, When::Absent)
                .unwrap();
            assert!(copier.lock().order.len() <= GROUNDS_AGAIN + 1);
            copies();
        };
        std::fs::create_dir_all(public.join("history")).unwrap();
        std::fs::write(public.join("history/f"), b"in the way").unwrap();
        let files: Vec<(String, Vec<u8>)> = (0..2 * GROUNDS_AGAIN as u8 + 3)
            .map(|n| {
                let bytes = vec![n; 40];
                let hash = Hash::of(Purpose::Sheet, &bytes).to_bytes();
                (format!("{}{}", archive::GROUNDS, to_hex(&hash)), bytes)
            })
            .collect();
        for (key, bytes) in &files {
            again.put(key, bytes, When::Absent).unwrap();
        }
        copies();
        let there = || {
            let right = |(key, bytes): &&(String, Vec<u8>)| {
                std::fs::read(public.join(key)).is_ok_and(|b| b == *bytes)
            };
            files.iter().filter(right).count()
        };
        publish();
        assert_eq!(there(), 0);
        assert_eq!(again.pending.before().unwrap().len(), files.len());
        // The folder takes them again.
        std::fs::remove_file(public.join("history/f")).unwrap();
        for n in 1..=3 {
            publish();
            assert_eq!(there(), files.len().min(n * GROUNDS_AGAIN));
        }
        assert_eq!(again.pending.before(), Some(Default::default()));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10197: the folder never holds a bundle without the ground's files that the bundle names, whenever the copies'
/// thread runs, whatever waits, and also at a start that copies all of them. The archiver writes the files first.
#[test]
fn i10197_the_folder_has_a_grounds_files_before_the_bundle_that_names_them() {
    use replica::history::{Bundle, DayIndex, WINDOW_LEAST};
    use replica::ids::{Hash, Purpose};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("grounds-first-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    // How many copies the thread places after a file is written, after its bundle is and after the index is.
    for (case, (after_file, after_bundle, after_index)) in [
        (0, 0, 0),
        (0, 0, 1),
        (0, 1, 0),
        (1, 0, 0),
        (1, 1, 0),
        (0, 1, 2),
    ]
    .into_iter()
    .enumerate()
    {
        let under = || Under {
            store: bucket.clone(),
            prefix: format!("w{case}/"),
        };
        let public = dir.join(format!("history-{case}"));
        let opened = |copier: &Arc<Copier>| {
            let mut again = Again::new(under(), public.clone(), header.stored().to_vec());
            again.copier = Some(Arc::clone(copier));
            again
        };
        // The ground's file of each bundle, by the bundle's key.
        let mut file_of = std::collections::BTreeMap::new();
        let steps = |again: &Again,
                     copier: &Copier,
                     file_of: &std::collections::BTreeMap<String, String>,
                     n: usize| {
            for _ in 0..n {
                if !again.place_first(copier) {
                    break;
                }
                for key in again.exported_bundles() {
                    let there = public.join(&file_of[&key]).is_file();
                    assert!(there, "case {case}: {key} is there, and not its ground");
                }
            }
        };
        let copier = Arc::new(Copier::new(1 << 20));
        let again = opened(&copier);
        again.put("header", header.stored(), When::Absent).unwrap();
        again.restore_public().unwrap();
        let mut index = DayIndex::default();
        // Six publishes a window, each a new copy of it that names a file of its own.
        for publish in 0..24i64 {
            let start = publish / 6 * WINDOW_LEAST * 2;
            let bytes = format!("a ground's file {publish}").into_bytes();
            let hash = Hash::of(Purpose::Sheet, &bytes).to_bytes();
            let file = format!("{}{}", archive::GROUNDS, to_hex(&hash));
            let state = Value::Map([(1, Value::Array(vec![])), (2, Value::Array(vec![]))].into());
            let bundle = Bundle::new(
                header.hash().to_bytes(),
                start,
                WINDOW_LEAST + publish,
                state,
                Value::Map(Default::default()),
            )
            .unwrap();
            let key = format!("bundles/00000000/{start:020}-{}", to_hex(&bundle.hash()));
            file_of.insert(key.clone(), file.clone());
            again.put(&file, &bytes, When::Absent).unwrap();
            steps(&again, &copier, &file_of, after_file);
            again
                .put(&key, &archive::bundle_stored(&bundle), When::Absent)
                .unwrap();
            steps(&again, &copier, &file_of, after_bundle);
            index.bundles.retain(|(s, _, _)| *s != start);
            index.bundles.push((start, key, bundle.hash()));
            let bytes = index.to_bytes().unwrap();
            again
                .put("bundles/00000000/index", &bytes, When::Absent)
                .unwrap();
            steps(&again, &copier, &file_of, after_index);
        }
        steps(&again, &copier, &file_of, usize::MAX);
        assert_eq!(again.pending.before(), Some(Default::default()));
        drop(again);
        // A start with an empty folder copies the bundles that the index names, each after its ground.
        std::fs::remove_dir_all(&public).unwrap();
        let copier = Arc::new(Copier::new(1 << 20));
        let start = opened(&copier);
        start.restore_public().unwrap();
        steps(&start, &copier, &file_of, usize::MAX);
        let named: Vec<String> = index.bundles.into_iter().map(|(_, key, _)| key).collect();
        assert_eq!(named.len(), 4);
        let mut there = start.exported_bundles();
        there.sort();
        assert_eq!(there, named);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10197: files of a large ground copied again never hold a day's index back for long, behind a folder so slow that it
/// takes only half of them between two publishes; and those that the folder never takes keep none of the others out.
#[test]
fn i10197_ground_files_copied_again_hold_back_neither_the_index_nor_each_other() {
    use replica::history::DayIndex;
    use replica::ids::{Hash, Purpose};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("grounds-slow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    // As many files that never go in as are copied again at a time, and before the others; or none.
    for (case, never) in [0, GROUNDS_AGAIN].into_iter().enumerate() {
        let under = Under {
            store: bucket.clone(),
            prefix: format!("w{case}/"),
        };
        let public = dir.join(format!("history-{case}"));
        let mut again = Again::new(under, public.clone(), header.stored().to_vec());
        again.put("header", header.stored(), When::Absent).unwrap();
        again.restore_public().unwrap();
        let copier = Arc::new(Copier::new(1 << 20));
        again.copier = Some(Arc::clone(&copier));
        std::fs::create_dir_all(public.join("history")).unwrap();
        std::fs::write(public.join("history/f"), b"in the way").unwrap();
        let files: Vec<String> = (0..(never + 4 * GROUNDS_AGAIN) as u8)
            .map(|n| {
                let bytes = [n; 40];
                let hash = Hash::of(Purpose::Sheet, &bytes).to_bytes();
                let key = format!("{}{}", archive::GROUNDS, to_hex(&hash));
                again.put(&key, &bytes, When::Absent).unwrap();
                key
            })
            .collect();
        while again.place_first(&copier) {}
        // The folder takes files again, but for those whose place a directory has.
        std::fs::remove_file(public.join("history/f")).unwrap();
        let (stuck, others) = files.split_at(never);
        for key in stuck {
            std::fs::create_dir_all(public.join(key)).unwrap();
        }
        let index_key = "bundles/00000000/index";
        let mut index = DayIndex::default();
        let mut last = 0;
        for publish in 1..=20 {
            let start = publish as i64 * 60;
            let key = format!("bundles/00000000/{start:020}");
            index.bundles.push((start, key, [0; 32]));
            let bytes = index.to_bytes().unwrap();
            again.put(index_key, &bytes, When::Absent).unwrap();
            for _ in 0..GROUNDS_AGAIN / 2 {
                again.place_first(&copier);
            }
            if let Ok(there) = std::fs::read(public.join(index_key)) {
                last = DayIndex::read(&there).unwrap().bundles.len();
            }
            assert!(
                publish - last < 3,
                "case {case}: after {publish} publishes the folder's index is that of the {last}th"
            );
        }
        assert!(
            others.iter().all(|k| public.join(k).is_file()),
            "case {case}"
        );
        while again.place_first(&copier) {}
        let left: Vec<String> = again.pending.before().unwrap().into_iter().collect();
        let mut never = stuck.to_vec();
        never.sort();
        assert_eq!(left, never, "case {case}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10197: a file of a large ground that is damaged in the store does not end a world's start: it is not placed, all
/// the others are, and it is not tried again while the world runs.
#[test]
fn i10197_a_damaged_ground_file_does_not_end_a_start() {
    use replica::ids::{Hash, Purpose};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("ground-damaged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = Under {
        store: bucket,
        prefix: "w/".into(),
    };
    let named = |bytes: &[u8]| {
        let hash = Hash::of(Purpose::Sheet, bytes).to_bytes();
        format!("{}{}", archive::GROUNDS, to_hex(&hash))
    };
    let (good, damaged) = (named(b"good"), named(b"as it was"));
    under.put("header", header.stored(), When::Absent).unwrap();
    under.put(&good, b"good", When::Absent).unwrap();
    under.put(&damaged, b"damaged", When::Absent).unwrap();
    let public = dir.join("history");
    for _ in 0..2 {
        let start = Again::new(under.clone(), public.clone(), header.stored().to_vec());
        start.restore_public().unwrap();
        assert_eq!(std::fs::read(public.join(&good)).unwrap(), b"good");
        assert!(!public.join(&damaged).exists());
        assert!(start.pending.grounds_again().is_empty());
        assert_eq!(
            std::fs::read(public.join("header")).unwrap(),
            header.stored()
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10378: a ground's file that a start finds damaged in the store is written again by the remake that follows it, and
/// the folder has it then. One that is whole at the second read stays, a world whose claim another process holds deletes
/// nothing, and a store that does not delete it holds back no start.
#[test]
fn i10378_a_damaged_ground_file_is_written_again() {
    use replica::ids::{Hash, Purpose};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("ground-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let hash = Hash::of(Purpose::Sheet, b"as it was");
    let key = format!("{}{}", archive::GROUNDS, to_hex(&hash.to_bytes()));
    // A store with the damaged file, and a start of the world over it that holds its claim as `ours` says.
    let world = |name: &str, ours: directoryd::backup::May| {
        let under = Under {
            store: bucket.clone(),
            prefix: format!("{name}/"),
        };
        under.put("header", header.stored(), When::Absent).unwrap();
        under.put(&key, b"damaged", When::Absent).unwrap();
        let start = Again::new(under.clone(), dir.join(name), header.stored().to_vec());
        (under, start.claimed(ours))
    };
    let kept = |under: &Under<Bucket>| under.get(&key).unwrap().map(|o| o.bytes);

    let (under, start) = world("damaged", Box::new(|| Ok(())));
    start.restore_public().unwrap();
    assert_eq!(kept(&under), None, "no damaged file is left");
    let mut shelf = archive::Shelf::new(start.clone(), "");
    let files = vec![(hash, b"as it was".to_vec())];
    shelf
        .take_files((files, [hash].into_iter().collect()), 0, 1)
        .unwrap();
    assert!(shelf.admits(0).unwrap(), "a minute that names it is kept");
    assert_eq!(kept(&under).as_deref(), Some(&b"as it was"[..]));
    let placed = || std::fs::read(dir.join("damaged").join(&key)).unwrap();
    assert_eq!(placed(), b"as it was");
    assert_eq!(start.pending.before(), Some(Default::default()));
    Again::new(under, dir.join("damaged"), header.stored().to_vec())
        .restore_public()
        .unwrap();
    assert_eq!(placed(), b"as it was");

    // The first read was at fault: the store has the file whole at the second one, and it is the answer.
    let (under, start) = world("misread", Box::new(|| panic!("no claim is asked for")));
    let old = under.get(&key).unwrap().unwrap();
    under.put(&key, b"as it was", When::Is(&old.etag)).unwrap();
    let read = start.ground_read_again(&key).unwrap().expect("whole");
    assert_eq!(read.bytes, b"as it was");
    assert_eq!(kept(&under).as_deref(), Some(&b"as it was"[..]));

    let (under, start) = world(
        "taken",
        Box::new(|| {
            Err(Refusal {
                name: worldd::backup_claim::TAKEN,
                detail: "staged".into(),
            })
        }),
    );
    assert_eq!(start.restore_public().unwrap_err().name, "claim-taken");
    assert_eq!(kept(&under).as_deref(), Some(&b"damaged"[..]));

    // A store that answers, and does not delete: the file stays, what is after it is copied, and the line says so.
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let under = Staged::store(&s, "keeps");
    under.put("header", header.stored(), When::Absent).unwrap();
    under.put(&key, b"damaged", When::Absent).unwrap();
    s.refuse_deletes(usize::MAX, 403, archive::GROUNDS);
    let public = dir.join("keeps");
    let start = Again::new(under.clone(), public.clone(), header.stored().to_vec());
    start.restore_public().unwrap();
    assert_eq!(kept(&under).as_deref(), Some(&b"damaged"[..]));
    assert_eq!(
        std::fs::read(public.join("header")).unwrap(),
        header.stored()
    );
    let said = start.ground_read_again(&key).unwrap().unwrap_err();
    assert!(said.contains("could not be removed"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9795: the folder's day index never names a bundle that is not there, whenever the copies' thread runs and
/// wherever the archiver stops for a store that does not answer. An open window's older bundles no longer wait once
/// the index names the newest, and at the end the folder holds the newest index and nothing is pending.
#[test]
fn i9795_the_folders_index_names_only_bundles_that_are_there() {
    use replica::history::DayIndex;
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("copies-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let index_key = "bundles/00000000/index";
    // How many copies the thread places after a bundle is handed, and after the index is; and whether it stands still
    // for ten publishes on the way.
    for (case, (after_bundle, after_index, still)) in [
        (0, 0, true),
        (0, 1, false),
        (1, 0, false),
        (1, 1, false),
        (2, 1, false),
        (1, 2, false),
        (1, 1, true),
        (9, 0, false),
    ]
    .into_iter()
    .enumerate()
    {
        let under = Under {
            store: bucket.clone(),
            prefix: format!("w{case}/"),
        };
        let public = dir.join(format!("history-{case}"));
        let again = Again::new(under, public.clone(), header.stored().to_vec());
        let copier = Copier::new(1 << 20);
        let file = || std::fs::read(public.join(index_key)).ok();
        let steps = |n: usize| {
            for _ in 0..n {
                let placed = again.place_first(&copier);
                let bundles = file().map_or(Vec::new(), |b| DayIndex::read(&b).unwrap().bundles);
                for (_, key, _) in bundles {
                    let there = public.join(&key).is_file();
                    assert!(there, "case {case}: the index names {key}, not there");
                }
                if !placed {
                    break;
                }
            }
        };
        let hand = |key: &str, bytes: &[u8]| {
            copier.hand(key, again.pending.begin(key), Some(bytes), &again.pending);
        };
        let mut index = DayIndex::default();
        for publish in 0..60i64 {
            // Six publishes a window; the last is its close, under its plain key.
            let start = publish / 6 * 60;
            let key = if publish % 6 == 5 {
                format!("bundles/00000000/{start:020}")
            } else {
                format!("bundles/00000000/{start:020}-{publish:064x}")
            };
            hand(&key, format!("bundle {publish}").as_bytes());
            index.bundles.retain(|(s, _, _)| *s != start);
            index.bundles.push((start, key, [0; 32]));
            let stands = still && (20..30).contains(&publish);
            if !stands {
                steps(after_bundle);
            }
            // A store that stops answering here leaves the thread to place all that waits, with no newer index.
            if publish == 40 {
                steps(usize::MAX);
            }
            hand(index_key, &index.to_bytes().unwrap());
            let hashed = {
                let w = copier.lock();
                assert_eq!(w.order.len(), w.copy.len(), "each key once");
                w.order.iter().filter(|k| k.contains('-')).count()
            };
            assert!(hashed <= 1, "case {case}: {hashed} open bundles wait");
            if !stands {
                steps(after_index);
            }
        }
        steps(usize::MAX);
        assert_eq!(file().unwrap(), index.to_bytes().unwrap(), "case {case}");
        assert!(again.pending.lock().failed.is_empty(), "case {case}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9795: an index drops a waiting bundle only for a newer one of its start that waits too. A remake writes its
/// bundles before any index names them, and an empty index of the next day, or one of the same day with its old
/// rows, may come between: they still wait, and stand before the index once it names them. A removal is never
/// dropped, and an index waits with its bytes however little room.
#[test]
fn i9795_an_index_drops_a_bundle_only_for_a_newer_one_that_waits() {
    use replica::history::DayIndex;
    let dir = std::env::temp_dir().join(format!("copies-ahead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pending = Pending::open(dir.join("pending"));
    let copier = Copier::new(0);
    let hand = |key: &str, bytes: Option<&[u8]>| {
        copier.hand(key, pending.begin(key), bytes, &pending);
    };
    let index = |rows: &[(i64, &str)]| {
        DayIndex {
            day: 2,
            bundles: rows
                .iter()
                .map(|(start, key)| (*start, (*key).to_owned(), [0; 32]))
                .collect(),
            thinned: None,
            unsure: Vec::new(),
        }
        .to_bytes()
        .unwrap()
    };
    let order = || copier.lock().order.iter().cloned().collect::<Vec<_>>();
    hand("bundles/2/200-a", Some(b"made"));
    hand("bundles/2/200-gone", None);
    hand(
        "bundles/2/index",
        Some(&index(&[(200, "bundles/2/200-old")])),
    );
    hand("bundles/2/index", Some(&index(&[])));
    assert_eq!(
        order(),
        ["bundles/2/200-a", "bundles/2/200-gone", "bundles/2/index"]
    );
    hand("bundles/2/260-b", Some(b"made"));
    hand(
        "bundles/2/index",
        Some(&index(&[
            (200, "bundles/2/200-a"),
            (260, "bundles/2/260-b"),
        ])),
    );
    let waiting = [
        "bundles/2/200-a",
        "bundles/2/200-gone",
        "bundles/2/260-b",
        "bundles/2/index",
    ];
    assert_eq!(order(), waiting);
    let named = std::collections::BTreeSet::from(waiting.map(str::to_owned));
    assert_eq!(pending.lock().failed.clone(), named, "all still pending");
    assert_eq!(copier.lock().in_store, 2, "the index keeps its bytes");
    // Its start under a newer key: the older bundle goes, the removal stays.
    hand("bundles/2/200-c", Some(b"made"));
    hand(
        "bundles/2/index",
        Some(&index(&[
            (200, "bundles/2/200-c"),
            (260, "bundles/2/260-b"),
        ])),
    );
    assert_eq!(
        order(),
        [
            "bundles/2/200-gone",
            "bundles/2/260-b",
            "bundles/2/200-c",
            "bundles/2/index"
        ]
    );
    // An index with the row from before, while the older one waits as well: the newer stays.
    hand("bundles/2/200-d", Some(b"made"));
    hand(
        "bundles/2/index",
        Some(&index(&[
            (200, "bundles/2/200-c"),
            (260, "bundles/2/260-b"),
        ])),
    );
    assert!(order().contains(&"bundles/2/200-d".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #8939: a public key the archiver deletes from the store (a bundle a remake no longer has) leaves the export
/// directory too, placed on the copier's thread or not, and is pending no more once it has.
#[test]
fn a_deleted_public_key_leaves_the_export_directory() {
    use replica::history::events::{EventIndex, events_key};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("deleted-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let index = EventIndex {
        day: 20781,
        hour: None,
        split: Vec::new(),
        rows: Vec::new(),
    }
    .to_bytes()
    .unwrap();
    for (n, copying) in [false, true].into_iter().enumerate() {
        let under = Under {
            store: bucket.clone(),
            prefix: format!("w{n}/"),
        };
        let public = dir.join(format!("history-{n}"));
        let mut again = Again::new(under.clone(), public.clone(), header.stored().to_vec());
        if copying {
            again = again.copying();
        }
        again.put("header", header.stored(), When::Absent).unwrap();
        again.restore_public().unwrap();
        let key = events_key(20781, None);
        again.put(&key, &index, When::Absent).unwrap();
        let settled = |there: bool| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while (public.join(&key).exists() != there
                || again.pending.before() != Some(Default::default()))
                && std::time::Instant::now() < end
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        settled(true);
        assert!(public.join(&key).exists(), "placed, copying {copying}");
        again.delete(&key).unwrap();
        settled(false);
        assert!(under.get(&key).unwrap().is_none(), "gone from the store");
        assert!(
            !public.join(&key).exists(),
            "and its copy, copying {copying}"
        );
        assert_eq!(again.pending.before(), Some(Default::default()));
    }
    // A bundle's copy whose key the store no longer holds, found by a start whose pending list is not complete
    // (here, none), goes; a day index stays.
    let under = Under {
        store: bucket.clone(),
        prefix: "w0/".into(),
    };
    let public = dir.join("history-0");
    let stray = "bundles/00000000/00000000000060000000";
    std::fs::create_dir_all(public.join("bundles/00000000")).unwrap();
    std::fs::write(public.join(stray), b"old").unwrap();
    std::fs::write(public.join("bundles/00000000/index"), b"day").unwrap();
    let _ = std::fs::remove_file(dir.join("history-0.pending"));
    let again = Again::new(under, public.clone(), header.stored().to_vec());
    again.restore_public().unwrap();
    assert!(!public.join(stray).exists(), "the stray copy is gone");
    assert!(public.join("bundles/00000000/index").exists());
    // A copy is never removed through a symlinked directory.
    let elsewhere = dir.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("00000000")).unwrap();
    std::fs::write(elsewhere.join("00000000/00000000000060000000"), b"kept").unwrap();
    std::fs::remove_dir_all(public.join("bundles")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, public.join("bundles")).unwrap();
    assert!(again.unplace(stray).is_err(), "refused through a symlink");
    assert!(elsewhere.join("00000000/00000000000060000000").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #5485: a start copies from the store only what the last run left pending and what the export directory lacks,
/// and its directory is then what a start that copies every key makes of the same store: after a kill between a
/// store write and its copy too. A key neither pending nor missing is not read.
#[test]
fn a_start_copies_only_what_the_last_run_left_pending() {
    use directoryd::directory::store::Store;
    use replica::history::events::{EventIndex, events_key};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("pending-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = || Under {
        store: bucket.clone(),
        prefix: "w/".into(),
    };
    let (public, pending) = (dir.join("history"), dir.join("history.pending"));
    let again = || Again::new(under(), public.clone(), header.stored().to_vec());
    // A write straight to the store, past any run's mirror.
    let overwrite = |key: &str, bytes: &[u8]| {
        let old = under().get(key).unwrap().unwrap();
        under().put(key, bytes, When::Is(&old.etag)).unwrap();
    };
    let index = |day: i64, split: Vec<i64>| {
        EventIndex {
            day,
            hour: None,
            split,
            rows: Vec::new(),
        }
        .to_bytes()
        .unwrap()
    };
    let keys: Vec<String> = (0..4).map(|d| events_key(20781 + d, None)).collect();
    // A run: each key written through the archiver's store, then its first start's copy, which copies all
    // (no list yet) and leaves a complete, empty one.
    let run = again();
    run.put("header", header.stored(), When::Absent).unwrap();
    for (d, key) in keys.iter().enumerate() {
        run.put(key, &index(20781 + d as i64, Vec::new()), When::Absent)
            .unwrap();
    }
    run.restore_public().unwrap();
    // The list's lines: its first line's word and count, then its keys.
    let listed = || {
        let text = std::fs::read_to_string(&pending).unwrap();
        let mut lines = text.lines().map(str::to_owned);
        let first: Vec<String> = lines
            .next()
            .unwrap()
            .split(' ')
            .map(str::to_owned)
            .collect();
        assert_eq!(first[0], PENDING_FORMAT);
        (first[1].parse::<u64>().unwrap(), lines.collect::<Vec<_>>())
    };
    assert_eq!(listed(), (0, Vec::new()));
    // The next run is killed right after a store write, before its copy (a staged kill in `Again::put`): the key
    // is listed, the copy never made, and all the run held in memory goes with it.
    let killed = again();
    KILLED_AFTER_STORE.set(true);
    let refused = killed
        .put(&keys[0], &index(20781, vec![1]), When::Absent)
        .unwrap_err();
    KILLED_AFTER_STORE.set(false);
    assert_eq!(refused.name, "killed");
    assert_eq!(
        under().get(&keys[0]).unwrap().unwrap().bytes,
        index(20781, vec![1])
    );
    assert_eq!(
        std::fs::read(public.join(&keys[0])).unwrap(),
        index(20781, Vec::new())
    );
    // Beside it, a key whose copy went missing, and one changed in the store with no run's write (no world does
    // that: it shows that a key neither pending nor missing is not read).
    std::fs::remove_file(public.join(&keys[1])).unwrap();
    overwrite(&keys[2], &index(20783, vec![2]));
    drop(killed);
    let start = again();
    start.restore_public().unwrap();
    assert_eq!(
        std::fs::read(public.join(&keys[0])).unwrap(),
        index(20781, vec![1])
    );
    assert_eq!(
        std::fs::read(public.join(&keys[1])).unwrap(),
        index(20782, Vec::new())
    );
    assert_eq!(
        std::fs::read(public.join(&keys[2])).unwrap(),
        index(20783, Vec::new()),
        "not pending and not missing: not read"
    );
    assert_eq!(listed(), (1, Vec::new()));
    // The same store copied whole into a fresh directory, as every start did before: the same bytes, the key
    // changed behind the runs' backs aside.
    let whole = dir.join("whole");
    Again::new(under(), whole.clone(), header.stored().to_vec())
        .restore_public()
        .unwrap();
    for key in ["header"]
        .into_iter()
        .chain(keys.iter().map(String::as_str))
    {
        let (ours, theirs) = (
            std::fs::read(public.join(key)).unwrap(),
            std::fs::read(whole.join(key)).unwrap(),
        );
        if key == keys[2] {
            assert_ne!(ours, theirs);
        } else {
            assert_eq!(ours, theirs, "{key}");
        }
    }
    // A list that is not complete (no first line: a file from before #5485, or one whose whole write failed)
    // copies every key.
    std::fs::write(&pending, format!("{}\n", keys[3])).unwrap();
    again().restore_public().unwrap();
    assert_eq!(
        std::fs::read(public.join(&keys[2])).unwrap(),
        index(20783, vec![2])
    );
    // Runs append, and a placed copy takes nothing out until the list is written whole again.
    let more = again();
    more.restore_public().unwrap();
    more.put(&keys[3], &index(20784, vec![3]), When::Absent)
        .unwrap();
    assert_eq!(listed(), (1, vec![keys[3].clone()]));
    // ... and past 16 KB of appends the list is written whole again, with only what is still pending.
    let mut longest = 0;
    for n in 0..600 {
        more.put(&keys[3], &index(20784, vec![n % 7]), When::Absent)
            .unwrap();
        longest = longest.max(std::fs::metadata(&pending).unwrap().len());
    }
    assert!(longest <= PENDING_MOST + 200, "{longest}");
    let (count, left) = listed();
    assert_eq!(count, 1);
    assert!(left.len() < 600 && left.iter().all(|k| *k == keys[3]));
    drop(more);
    // A list that cannot be written (here a directory in its place) is never taken as complete: the start after
    // copies every key, and the list is complete again once it can be written.
    std::fs::remove_file(&pending).unwrap();
    std::fs::create_dir(&pending).unwrap();
    let blocked = again();
    blocked.restore_public().unwrap();
    blocked
        .put(&keys[1], &index(20782, vec![5]), When::Absent)
        .unwrap();
    assert!(Pending::open(pending.clone()).lock().before.is_none());
    std::fs::remove_dir(&pending).unwrap();
    blocked
        .put(&keys[1], &index(20782, vec![6]), When::Absent)
        .unwrap();
    assert_eq!(listed(), (0, Vec::new()));
    drop(blocked);
    // Every 16th start, and a week after the last whole copy, copies every key; the count starts again after it.
    let now = unix_s();
    let at = |starts: u64, since: u64| {
        std::fs::write(&pending, format!("{PENDING_FORMAT} {starts} {since}\n")).unwrap();
        Pending::opened(pending.clone(), now)
            .lock()
            .before
            .is_some()
    };
    assert!(at(0, now) && at(PENDING_STARTS - 2, now));
    assert!(!at(PENDING_STARTS - 1, now));
    assert!(at(3, now - PENDING_AGE_S + 60));
    assert!(!at(3, now - PENDING_AGE_S));
    std::fs::write(
        &pending,
        format!("{PENDING_FORMAT} {} {now}\n", PENDING_STARTS - 1),
    )
    .unwrap();
    let due = again();
    due.restore_public().unwrap();
    assert_eq!(listed(), (0, Vec::new()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #8923: a fork's store keeps the observed bundles of format 2 (before the bucketed digest) under their hash
/// keys. A start that reads one (a whole copy, or a key missing from the export directory) skips it: the bundle is
/// not placed and stays in the store, and the archiver's open goes on, as do its writes.
#[test]
fn a_start_skips_a_bundle_of_an_older_format() {
    use replica::history::events::{EventIndex, events_key};
    use replica::history::{Bundle, WINDOW_LEAST};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("older-bundle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = || Under {
        store: bucket.clone(),
        prefix: "w/".into(),
    };
    let public = dir.join("history");
    let again = || Again::new(under(), public.clone(), header.stored().to_vec());
    // A run's keys: the header and an events index, written through the archiver.
    let run = again();
    run.put("header", header.stored(), When::Absent).unwrap();
    let index = |day: i64| {
        EventIndex {
            day,
            hour: None,
            split: Vec::new(),
            rows: Vec::new(),
        }
        .to_bytes()
        .unwrap()
    };
    run.put(&events_key(20781, None), &index(20781), When::Absent)
        .unwrap();
    drop(run);
    // A bundle of format 2 in the store, as an older worldd stored it: deflate (one stored block) of its bytes.
    let snapshot = Value::Map([(1, Value::Array(vec![])), (2, Value::Array(vec![]))].into());
    let now = Bundle::new(
        header.hash().to_bytes(),
        59_500_000,
        WINDOW_LEAST,
        snapshot,
        Value::Map(Default::default()),
    )
    .unwrap();
    let Value::Map(mut fields) = decode(now.bytes()).unwrap().value else {
        panic!("a bundle is a map")
    };
    fields.insert(1, Value::Uint(2));
    fields.insert(7, Value::Map(Default::default()));
    let body = encode(&Value::Map(fields)).unwrap();
    assert_eq!(Bundle::read(&body).unwrap_err().name, "history-format");
    let n = u16::try_from(body.len()).unwrap();
    let stored: Vec<u8> = [
        vec![1],
        n.to_le_bytes().to_vec(),
        (!n).to_le_bytes().to_vec(),
        body.clone(),
    ]
    .concat();
    assert_eq!(archive::bundle_body(&stored).unwrap(), body);
    let old = format!(
        "bundles/00000000/{:020}-{}",
        now.start,
        to_hex(&sha256(&body))
    );
    under().put(&old, &stored, When::Absent).unwrap();
    // A whole copy (no list yet: a fresh export directory) skips it and places the rest.
    let start = again();
    start.restore_public().unwrap();
    assert!(!public.join(&old).exists());
    assert_eq!(
        std::fs::read(public.join(events_key(20781, None))).unwrap(),
        index(20781)
    );
    assert_eq!(
        std::fs::read(public.join("header")).unwrap(),
        header.stored()
    );
    // The archiver goes on: a later write is stored and placed.
    start
        .put(&events_key(20782, None), &index(20782), When::Absent)
        .unwrap();
    assert_eq!(
        std::fs::read(public.join(events_key(20782, None))).unwrap(),
        index(20782)
    );
    drop(start);
    // A start whose list is complete reads the key again (missing from the directory) and skips it again; the
    // store still holds it: a start deletes nothing.
    again().restore_public().unwrap();
    assert!(!public.join(&old).exists());
    assert_eq!(under().get(&old).unwrap().unwrap().bytes, stored);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A minute in the store that holds more than one may, as an older build wrote it: a start passes over it, says so
/// once and counts it, and copies everything else, in a new folder too. A damaged minute still ends the start, also a
/// too large one that is cut or changed.
#[test]
fn a_start_passes_over_a_minute_too_large_and_not_over_a_damaged_one() {
    use replica::history::events::{EventIndex, events_key};
    use replica::history::{Bundle, WINDOW_LEAST};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("start-too-large-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let under = || Under {
        store: store.clone(),
        prefix: "h/w/".into(),
    };
    let start = |folder: &str| {
        let to = dir.join(folder);
        Again::new(under(), to, header.stored().to_vec()).restore_public()
    };
    let index = EventIndex {
        day: 20781,
        hour: None,
        split: Vec::new(),
        rows: Vec::new(),
    };
    let (last, index) = (events_key(20781, None), index.to_bytes().unwrap());
    under().put(&last, &index, When::Absent).unwrap();
    // The keys of a minute from `at` that holds `bytes`, under its start and its hash, and as it is stored.
    let minute = |at: i64, bytes: usize| {
        let nothing = Value::Map([(1, Value::Array(vec![])), (2, Value::Array(vec![]))].into());
        let view = Value::Map([(8, Value::Array(vec![Value::Bytes(vec![7; bytes])]))].into());
        let made = Bundle::new(header.hash().to_bytes(), at, WINDOW_LEAST, nothing, view);
        let made = made.unwrap();
        let plain = format!("bundles/00000000/{at:020}");
        let hashed = format!("{plain}-{}", to_hex(&made.hash()));
        (plain, hashed, archive::bundle_stored(&made))
    };
    let (plain, large, stored) = minute(59_900_000, 160 << 20);
    let (_, beside, other) = minute(119_900_000, 100);
    under().put(&large, &stored, When::Absent).unwrap();
    under().put(&beside, &other, When::Absent).unwrap();
    let before = measures::HISTORY_EXPORT.count();
    for folder in ["history", "history", "a new folder"] {
        start(folder).unwrap();
        let public = dir.join(folder);
        assert!(!public.join(&large).exists());
        assert_eq!(std::fs::read(public.join(&last)).unwrap(), index);
        assert_eq!(std::fs::read(public.join(&beside)).unwrap(), other);
    }
    assert!(measures::HISTORY_EXPORT.count() >= before + 3);
    assert!(
        !measures::HISTORY_EXPORT.fault(&plain, "again"),
        "one line for the minute"
    );
    // Cut, or with a bit changed, past what one may hold and before it; and an ordinary minute cut.
    let changed = |at: usize| {
        let mut bad = stored.clone();
        bad[at] ^= 0x10;
        bad
    };
    let end = stored.len();
    for bad in [
        stored[..end - 1].to_vec(),
        stored[..end / 2].to_vec(),
        changed(end - end / 20),
        changed(end / 2),
    ] {
        let now = under().get(&large).unwrap().unwrap().etag;
        under().put(&large, &bad, When::Is(&now)).unwrap();
        assert_eq!(start("history").unwrap_err().name, "history-inflate");
    }
    under().delete(&large).unwrap();
    let now = under().get(&beside).unwrap().unwrap().etag;
    let cut = &other[..other.len() - 1];
    under().put(&beside, cut, When::Is(&now)).unwrap();
    assert_eq!(start("another folder").unwrap_err().name, "history-inflate");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A running world whose minute grows too large says so and saves on: the archiver takes every part, and the
/// minutes after it are there; after a start over again too, which finds nothing it would end at.
#[test]
fn a_minute_too_large_ends_no_archiver() {
    let _one = ONE_ARCHIVER.lock().unwrap_or_else(|e| e.into_inner());
    let mut world = Staged::new("archiver-too-large", false);
    let last = replica::effects::Part::read(world.parts.last().unwrap()).unwrap();
    let last = last.effects.last().unwrap().envelope;
    let (minute, began) = (60_000_000, 20 * 60_000_000);
    assert!(last.at < began);
    let mut at = vec![began];
    at.extend((1..=6).map(|s| began + s * 1_000_000));
    at.extend([began + minute, began + 2 * minute]);
    for (i, at) in at.into_iter().enumerate() {
        let bytes = if (1..=6).contains(&i) { 26 << 20 } else { 1 };
        let mut envelope = last;
        envelope.sequence += 1 + i as u64;
        envelope.at = at;
        envelope.node = world.root;
        let effect = replica::effects::Effect {
            envelope,
            body: replica::effects::Body::Changes(vec![replica::effects::ChangeRec {
                change: replica::effects::Change::Set {
                    node: world.root,
                    field: 77,
                    to: Value::Bytes(vec![i as u8; bytes]),
                    by: None,
                },
                rest: Default::default(),
            }]),
            events: None,
            rest: Default::default(),
        };
        let part = Value::Map(
            [
                (1, Value::Bytes(world.header.hash().to_bytes())),
                (2, Value::Array(vec![effect.to_value()])),
            ]
            .into(),
        );
        let part = encode(&part).unwrap();
        world.log.append(part.clone()).unwrap();
        world.parts.push(part);
    }
    world.log.wait_durable(world.parts.len() as u64).unwrap();
    let s = directoryd::directory::stand_in::StandIn::start(1000).unwrap();
    let before = measures::HISTORY_EXPORT.count();
    for run in 1..=2 {
        let mut work = world.at_work(&s, "w");
        for (n, p) in world.parts.iter().enumerate() {
            work.off.take(n as u64, p, false);
        }
        let (again, ended) = work.ends();
        ended.expect("no minute ends it");
        let ix = again.get("bundles/00000000/index").unwrap().unwrap();
        let ix = replica::history::DayIndex::read(&ix.bytes).unwrap();
        let rows: Vec<i64> = ix.bundles.iter().map(|(s, _, _)| *s).collect();
        assert!(!rows.contains(&began), "run {run}: {rows:?}");
        assert!(rows.ends_with(&[began + minute, began + 2 * minute]));
        for (_, key, _) in &ix.bundles {
            assert!(again.public.join(key).exists(), "run {run}: {key}");
        }
        assert!(measures::HISTORY_EXPORT.count() >= before + run);
    }
    let left_out = format!("bundles/00000000/{began:020}");
    assert!(
        !measures::HISTORY_EXPORT.fault(&left_out, "again"),
        "said, and by its name"
    );
    let _ = std::fs::remove_dir_all(&world.dir);
}

#[test]
fn w3c_public_history_mirror_is_strict_immutable_and_symlink_safe() {
    use directoryd::directory::store::Store;
    use replica::history::{Bundle, DayIndex, WINDOW_LEAST};
    let header = Header::read(&fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("w3c-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bucket = Shared(Arc::new(Patient::new(
        supervisor::bucket::Bucket::parse(
            &format!("folder:{}", dir.join("store").display()),
            |_| String::new(),
        )
        .unwrap()
        .into(),
    )));
    let public = dir.join("public");
    let adapter = Again::new(
        Under {
            store: bucket.clone(),
            prefix: "archive-test/".into(),
        },
        public.clone(),
        header.stored().to_vec(),
    );
    adapter
        .put("header", header.stored(), When::Absent)
        .unwrap();
    adapter
        .put("archive/base/private", b"private-base", When::Absent)
        .unwrap();
    adapter
        .put("archive/obj/private", b"private-input", When::Absent)
        .unwrap();
    assert!(!public.join("archive").exists());
    assert!(
        adapter
            .put("archive/base/private", b"replacement", When::Absent)
            .is_err()
    );
    assert_eq!(
        adapter.get("archive/base/private").unwrap().unwrap().bytes,
        b"private-base"
    );
    let snapshot = Value::Map([(1, Value::Array(vec![])), (2, Value::Array(vec![]))].into());
    let bundle = Bundle::new(
        header.hash().to_bytes(),
        59_500_000,
        WINDOW_LEAST,
        snapshot,
        Value::Map(Default::default()),
    )
    .unwrap();
    let key = format!(
        "bundles/00000000/{:020}-{}",
        bundle.start,
        to_hex(&bundle.hash())
    );
    adapter
        .put(&key, &archive::bundle_stored(&bundle), When::Absent)
        .unwrap();
    let index = DayIndex {
        day: 0,
        bundles: vec![(bundle.start, key.clone(), bundle.hash())],
        thinned: None,
        unsure: Vec::new(),
    };
    adapter
        .put(
            "bundles/00000000/index",
            &index.to_bytes().unwrap(),
            When::Absent,
        )
        .unwrap();
    assert_eq!(
        archive::bundle_body(&std::fs::read(public.join(&key)).unwrap()).unwrap(),
        bundle.bytes()
    );
    let first = std::fs::read(public.join(&key)).unwrap();
    assert!(adapter.put(&key, b"changed", When::Absent).is_err());
    assert_eq!(std::fs::read(public.join(&key)).unwrap(), first);
    std::fs::remove_dir_all(&public).unwrap();
    adapter.restore_public().unwrap();
    assert_eq!(
        std::fs::read(public.join("header")).unwrap(),
        header.stored()
    );
    assert_eq!(std::fs::read(public.join(&key)).unwrap(), first);
    assert!(!public.join("archive").exists());
    let escaped = dir.join("escape");
    std::fs::create_dir_all(&escaped).unwrap();
    std::fs::remove_file(public.join("header")).unwrap();
    std::os::unix::fs::symlink(escaped.join("header"), public.join("header")).unwrap();
    assert_eq!(
        adapter.mirror("header", header.stored()).unwrap_err().name,
        "history-export"
    );
    assert!(!escaped.join("header").exists());
    for key in [
        "archive/head",
        "archive/range/1",
        "../header",
        "bundles/0/../header",
        "tokens",
        "history/others/events/0",
        "history/everyone/events/0/24",
    ] {
        assert!(!history_public_key(key), "{key}");
    }
}

/// The actual served bootstrap and physical replay boundary, from a filtered fork's checkpoint after a join.
#[test]
fn w3d_served_fork_checkpoint_and_restart_feed_a_fresh_stream_reader() {
    use replica::effects::{
        Actor, Body, Cause, Change, ChangeRec, Envelope, FIXTURE_HEADER, Part, Rest, TimerRec,
    };
    use replica::ids::{Hash, Purpose, Version};
    use replica::pose::{Pose, Quat, Support};
    use replica::stream::Player;
    use replica::tree::Tree;
    use sim::checkpoint::fork::{Request, fork_with_kinds};
    use sim::checkpoint::{Blobs, Checkpoints, restore};
    use std::sync::atomic::Ordering;

    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let root_kind = header
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap()
        .clone();
    let body_kind = header
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:body@"))
        .unwrap()
        .clone();
    let mut parent = Tree::start(header.zone, root_kind);
    let id = |counter| Id::new(Scope([0x77; 16]), counter).unwrap();
    let pose = Pose {
        frame: Frame {
            node: header.zone,
            slot: None,
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: header.zone,
            height: 0,
        },
    };
    let effect = |sequence, at, node, body| {
        Effect {
            envelope: Envelope {
                sequence,
                at,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        }
        .to_value()
    };
    let changes = |items: Vec<Change>| {
        Body::Changes(
            items
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        )
    };
    let part = |h: &Header, records: Vec<Value>| {
        Part::read(
            &encode(&Value::Map(
                [
                    (1, Value::Bytes(h.hash().to_bytes())),
                    (2, Value::Array(records)),
                ]
                .into(),
            ))
            .unwrap(),
        )
        .unwrap()
    };
    // Enough real state changes for the normal fork seed's existing sequence allocation.
    let originals: Vec<Value> = (0..6)
        .map(|s| {
            effect(
                s,
                0,
                header.zone,
                changes(vec![Change::Set {
                    node: header.zone,
                    field: 20,
                    to: Value::Uint(s),
                    by: None,
                }]),
            )
        })
        .collect();
    let imported = part(&header, originals);
    parent.apply(&header, &imported).unwrap();
    let d = std::env::temp_dir().join(format!("w3d-served-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut checkpoints = Checkpoints::open(&d.join("parent"), 1 << 20, Blobs::default()).unwrap();
    let version = Version {
        lineage: header.lineage,
        zone: header.zone,
        epoch: header.epoch,
        sequence: parent.next(),
    };
    checkpoints
        .take(&mut parent, version, 1, b"parent seed")
        .unwrap();
    checkpoints.wait().unwrap();
    let real = 1_000_000_000_000;
    let mut forked = fork_with_kinds(
        &d.join("parent"),
        &d.join("fork"),
        Request {
            through: id(99),
            scope: Scope([0xf3; 16]),
            seed: vec![0xf3; 32],
            real_us: real,
            build: Hash::of(Purpose::Fixture, b"w3d served").to_bytes(),
            every: 1 << 20,
        },
        std::slice::from_ref(&body_kind),
    )
    .unwrap();
    // K6 seals its first checkpoint before recording the fork's initial mapping in physical record 0.
    // The observer can use that validated durable mapping, but the reader must receive it through replay.
    let first = restore(&d.join("fork/ckpt")).unwrap().unwrap();
    assert_eq!(first.root.record, 0);
    assert!(first.tree.time().is_empty());
    let first_sequence = first.tree.next();
    let first_state = first.tree.to_state();
    let mut validated = Replica::restored(forked.header.clone(), first.tree, first_sequence);
    let head = Part::read(&forked.head).unwrap();
    validated.apply(&head).unwrap();
    let observer = first_stream_mapping(&head, &forked.header, 0, real + 1_000_000).unwrap();
    assert_eq!((observer.record, observer.sequence), (0, first_sequence));
    assert_eq!(observer.mapping.world_us, 0);
    assert_eq!(observer.mapping.real_us, real);
    let first_found = sim::log::recover(&std::fs::read(d.join("fork/log")).unwrap()).unwrap();
    assert_eq!(first_found.records, vec![forked.head.clone()]);
    let key = Key {
        node: forked.header.zone,
        level: Level::Full,
        audience: Audience::Everyone,
    };
    let first_tier = Tier::start(
        forked.header.clone(),
        first_state.clone(),
        Redactions::default(),
        forked.log.durable_mark(),
    )
    .unwrap();
    let first_sub = first_tier.subscribe(vec![key], BOUND);
    let first_views = d.join("first-views");
    let first_writer = stream_writer(
        &first_views,
        &forked.header,
        &key,
        &first_state,
        true,
        real + 1_000_000,
        Some(observer),
    )
    .unwrap();
    let first_stop = Arc::new(AtomicBool::new(false));
    let first_following =
        view_out::follow(first_writer, first_sub, first_stop.clone(), move || {
            real + 1_000_000
        });
    replay_stream(&first_tier, &first_found, 0);
    let first_stats = first_tier.close();
    assert!(first_stats.fault.is_none(), "{:?}", first_stats.fault);
    first_stop.store(true, Ordering::Relaxed);
    let first_writer = first_following.join().unwrap().unwrap();
    assert_eq!(
        first_writer.written().parts,
        2,
        "checkpoint then the original mapping exactly once"
    );
    let first_pointer =
        stream::Pointer::read(&std::fs::read(first_writer.dir().join(stream::POINTER)).unwrap())
            .unwrap();
    assert_eq!(first_pointer.anchor_world, 1_000_000);
    let first_header = first_views.join(format!(
        "{}/{}-{}/{}/headers/{}",
        to_hex(&forked.header.lineage.0),
        to_hex(&forked.header.zone.scope().0),
        forked.header.zone.counter(),
        forked.header.epoch,
        to_hex(&first_pointer.header)
    ));
    let mut first_player = Player::start(&std::fs::read(first_header).unwrap()).unwrap();
    for number in 0..first_writer.written().parts {
        let played = first_player
            .play(&std::fs::read(first_writer.dir().join(number.to_string())).unwrap())
            .unwrap();
        if let Some(hash) = played.hash {
            assert!(hash);
        }
    }
    assert_eq!(
        first_player.replica().tree().to_state(),
        forked.tree.to_state()
    );
    assert_eq!(
        first_player.replica().tree().time(),
        &[TimeEffect::Mapping(observer.mapping)]
    );
    let body = id(1);
    let soul = id(2);
    let timer = Id::new(Scope([0xe6; 16]), 0).unwrap();
    let sequence = forked.tree.next();
    let joined = part(
        &forked.header,
        vec![
            effect(
                sequence,
                2_000_000,
                header.zone,
                changes(vec![
                    Change::Create {
                        node: body,
                        kind: body_kind,
                        pose,
                        audience: Audience::Everyone,
                        fields: Default::default(),
                    },
                    Change::Link {
                        link: id(3),
                        ty: Name::new("souls:body-of").unwrap(),
                        ends: [body, soul],
                        owner: replica::world_model::End::First,
                        audience: Audience::Everyone,
                    },
                ]),
            ),
            effect(
                sequence + 1,
                2_000_000,
                header.zone,
                Body::Timers(vec![TimerRec::Set {
                    timer,
                    due: 6_000_000,
                    name: Name::new("souls:light").unwrap(),
                }]),
            ),
        ],
    );
    forked.tree.apply(&forked.header, &joined).unwrap();
    let record = forked.log.append(joined.stored().to_vec()).unwrap();
    forked.log.wait_durable(record + 1).unwrap();
    let base = record + 1;
    let version = Version {
        lineage: forked.header.lineage,
        zone: forked.header.zone,
        epoch: forked.header.epoch,
        sequence: forked.tree.next(),
    };
    forked
        .checkpoints
        .take(&mut forked.tree, version, base, b"joined checkpoint")
        .unwrap();
    forked.checkpoints.wait().unwrap();
    let checkpoint = restore(&d.join("fork/ckpt")).unwrap().unwrap();
    assert_eq!(checkpoint.root.record, base);
    assert!(checkpoint.tree.timers().contains_key(&timer));
    let next = checkpoint.tree.next();
    let after = part(
        &forked.header,
        vec![effect(
            next,
            6_000_000,
            header.zone,
            Body::Timers(vec![
                TimerRec::Clear { timer },
                TimerRec::Set {
                    timer: id(4),
                    due: 9_000_000,
                    name: Name::new("souls:light").unwrap(),
                },
            ]),
        )],
    );
    forked.tree.apply(&forked.header, &after).unwrap();
    forked.log.append(after.stored().to_vec()).unwrap();
    let storage = forked.log.close();
    let (log, found) = Log::open(storage, EPOCH).unwrap();
    assert_eq!(
        found.after(base).len(),
        1,
        "only one post-checkpoint durable record"
    );
    let initial = checkpoint.tree.to_state();
    let tier = Tier::start(
        forked.header.clone(),
        initial.clone(),
        Redactions::default(),
        log.durable_mark(),
    )
    .unwrap();
    let sub = tier.subscribe(vec![key], BOUND);
    let views = d.join("views");
    let writer = stream_writer(
        &views,
        &forked.header,
        &key,
        &initial,
        true,
        real + 7_000_000,
        None,
    )
    .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let following = view_out::follow(writer, sub, stop.clone(), move || real + 7_000_000);
    replay_stream(&tier, &found, base);
    let stats = tier.close();
    assert!(stats.fault.is_none(), "{:?}", stats.fault);
    stop.store(true, Ordering::Relaxed);
    let writer = following.join().unwrap().unwrap();
    assert_eq!(
        writer.written().parts,
        2,
        "checkpoint seed then exactly one post-base record"
    );
    let pointer =
        stream::Pointer::read(&std::fs::read(writer.dir().join(stream::POINTER)).unwrap()).unwrap();
    assert_eq!(pointer.newest, Some(1));
    assert_eq!(pointer.anchor_world, 7_000_000);
    // The writer may add missing checkpoint kind pins using its existing seed contract; the pointer names it.
    let header_path = views.join(format!(
        "{}/{}-{}/{}/headers/{}",
        to_hex(&forked.header.lineage.0),
        to_hex(&forked.header.zone.scope().0),
        forked.header.zone.counter(),
        forked.header.epoch,
        to_hex(&pointer.header)
    ));
    let mut player = Player::start(&std::fs::read(header_path).unwrap()).unwrap();
    for number in 0..writer.written().parts {
        let played = player
            .play(&std::fs::read(writer.dir().join(number.to_string())).unwrap())
            .unwrap();
        if let Some(hash) = played.hash {
            assert!(hash);
        }
    }
    assert_eq!(player.replica().tree().to_state(), forked.tree.to_state());
    assert!(player.replica().tree().to_state().nodes.contains_key(&body));
    assert!(!player.replica().tree().timers().contains_key(&timer));
    // Ordinary non-checkpoint creation still starts empty and consumes its complete import once.
    let empty = Replica::start(header.stored()).unwrap();
    let mut seeded = stream_writer(
        &d.join("seeded"),
        &header,
        &Key {
            node: header.zone,
            ..key
        },
        &empty.tree().to_state(),
        false,
        real,
        None,
    )
    .unwrap();
    assert_eq!(seeded.written().parts, 0);
    seeded
        .frame(
            &encode(&Value::Map(
                [(
                    8,
                    Value::Array(imported.effects.iter().map(Effect::to_value).collect()),
                )]
                .into(),
            ))
            .unwrap(),
        )
        .unwrap();
    seeded.flush().unwrap();
    let mut ordinary = Player::start(header.stored()).unwrap();
    ordinary
        .play(&std::fs::read(seeded.dir().join("0")).unwrap())
        .unwrap();
    assert_eq!(ordinary.replica().tree().to_state(), parent.to_state());
    drop(log.close());
    std::fs::remove_dir_all(d).unwrap();
}

/// #3672: the planner `Town::with_planner_on` clones answers every query as `Town::copy`'s second assembly does.
#[test]
fn planner_clone_answers_as_the_assembled_copy() {
    let facts = testworld::generate(1, 0).unwrap();
    let built = build(&facts.text, &[]).unwrap();
    let initial = Replica::start(built.header.stored()).unwrap();
    let (mut town, mut planner) = recovered_towns(
        &built,
        &initial,
        std::slice::from_ref(&built.part),
        &[],
        &[],
    )
    .unwrap();
    let mut copy = town.copy().unwrap();
    for t in [&mut town, &mut planner, &mut copy] {
        t.prepare_classes([replica::kinds::sizes::Size::Large])
            .unwrap();
    }
    assert_eq!(planner.tree.to_state(), copy.tree.to_state());
    let floors: Vec<Id> = copy.surfaces.keys().copied().collect();
    assert!(
        floors.len() > 1,
        "the test world has floors besides the ground"
    );
    assert_eq!(planner.surfaces.keys().copied().collect::<Vec<_>>(), floors);
    let ask = |t: &mut Town| {
        let view = t.view();
        let mut out = Vec::new();
        for &node in &floors {
            for x in (-30_000..=30_000).step_by(2_500) {
                for z in (-30_000..=30_000).step_by(2_500) {
                    let at = Vec3::new(x, 0, z);
                    out.push(format!(
                        "{:?} {:?} {:?}",
                        view.on_floor(node, at),
                        view.stand_near(node, at, 1, None),
                        view.stand_near(node, at, skills::form_runner::REACH, None)
                    ));
                }
            }
        }
        out
    };
    let (cloned, assembled) = (ask(&mut planner), ask(&mut copy));
    assert!(cloned.iter().any(|a| !a.contains("None None")));
    assert_eq!(cloned, assembled);
    assert_eq!(ask(&mut town), assembled);
}

/// S5: a kept courses text is the bytes [`courses`] computes; a torn cache, changed entries, or a kept text that
/// does not load are computed again, never a start's end.
#[test]
fn s5_kept_courses_equal_the_computed_and_a_torn_stale_or_bad_cache_is_computed_again() {
    let facts = testworld::generate(1, 0).expect("test world").text;
    let entries = |extra: &str| {
        vec![(
            "testworld:planter".to_owned(),
            replica::rules::json::parse(&format!(r#"{{"kind":"testworld:planter"{extra}}}"#))
                .expect("an entry"),
        )]
    };
    let (a, b) = (entries(""), entries(r#","note":"changed""#));
    let dir = std::env::temp_dir().join(format!("s5-courses-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("facts.courses");
    let fresh = courses(&facts, &a).expect("computed");
    assert_eq!(
        courses_cached(None, &facts, &a).expect("no cache"),
        (fresh.clone(), false)
    );
    assert_eq!(
        courses_cached(Some(&path), &facts, &a).expect("kept"),
        (fresh.clone(), false)
    );
    assert_eq!(
        courses_cached(Some(&path), &facts, &a).expect("a hit"),
        (fresh.clone(), true)
    );
    // Torn: cut short, as a crash mid-write without the sync would leave it.
    let whole = std::fs::read(&path).expect("the cache");
    std::fs::write(&path, &whole[..whole.len() / 2]).expect("torn");
    assert_eq!(
        courses_cached(Some(&path), &facts, &a).expect("torn"),
        (fresh.clone(), false)
    );
    // Other entries: computed for them, not the kept text.
    let other = courses(&facts, &b).expect("computed");
    assert_eq!(
        courses_cached(Some(&path), &facts, &b).expect("stale"),
        (other, false)
    );
    // A kept text that matches its key and hash but does not load: the start computes it again.
    let bad = "not facts";
    let key = courses_key(&facts, &a);
    std::fs::write(
        &path,
        format!("{key} {}\n{bad}", to_hex(&sha256(bad.as_bytes()))),
    )
    .expect("bad");
    assert_eq!(
        courses_cached(Some(&path), &facts, &a).expect("read"),
        (bad.to_owned(), true)
    );
    let built = build_with(Some(&path), &facts, &a).expect("built again");
    assert_eq!(
        built.header.hash(),
        build_with(None, &facts, &a).expect("built").header.hash()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1960: a creator places a thing of a kind the world has an entry for but no seeded thing of. Without the
/// entry, the kind is not pinned and the place is refused `edit.kind-unknown`; with it, the place commits.
#[test]
fn a_creator_places_an_entry_kind_no_seeded_thing_uses() {
    use replica::edit::{Edit, Op, Ref, Spot, World, check};
    use replica::pose::{Quat, Support};
    let facts = testworld::generate(1, 0).expect("test world").text;
    let entry = || {
        vec![(
            "testworld:planter".to_owned(),
            replica::rules::json::parse(r#"{"kind":"testworld:planter"}"#).expect("an entry"),
        )]
    };
    let attempt = |entries: &[(String, Json)]| {
        let built = build(&facts, entries).expect("builds");
        let pinned = built
            .rules
            .kinds
            .keys()
            .find(|k| plain(k) == "testworld:planter")
            .cloned();
        let start = Replica::start(built.header.stored()).expect("a replica");
        let mut live = start.frozen();
        live.apply(&replica::effects::Part::read(&built.part).expect("the part"))
            .expect("applies");
        let creator = Id::new(Scope([0xc0; 16]), 1).expect("an id");
        let world = World {
            creator,
            kinds: built.rules.kinds.clone(),
        };
        let kind = Name::new(
            pinned
                .as_deref()
                .unwrap_or(&format!("testworld:planter@1220{}", "00".repeat(32))),
        )
        .expect("a name");
        let edit = Edit {
            intent: Id::new(Scope([0x11; 16]), 1).expect("an id"),
            actor: replica::effects::Actor::Creator(creator),
            planned: live.version(),
            ops: vec![Op::Place {
                name: 0,
                kind,
                parent: Ref::Node(built.ground),
                at: Spot {
                    slot: None,
                    position: Vec3::new(0, 0, 0),
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }],
            claim: None,
        };
        (pinned.is_some(), check(edit, &live, &world).map(|_| ()))
    };
    let (pinned, without) = attempt(&[]);
    assert!(!pinned, "the seeded test world has no planter");
    assert_eq!(without.expect_err("refused").name, "edit.kind-unknown");
    let (pinned, with) = attempt(&entry());
    assert!(pinned, "the entry's kind is pinned");
    with.expect("the place commits");
    // The same entries give the same header: every start of the world agrees.
    assert_eq!(
        build(&facts, &entry()).unwrap().header.hash(),
        build(&facts, &entry()).unwrap().header.hash()
    );
}

#[test]
fn creator_export_preserves_pins_and_names_the_boot_body_admission() {
    let facts = testworld::generate(1, 0).expect("test world").text;
    let imported = import_eden::load(&facts).expect("loads");
    let entries = vec![(
        "creator:table".to_owned(),
        replica::rules::json::parse(r#"{"roles":{"creator:a":{},"creator:b":{}}}"#).expect("roles"),
    )];
    let built = build(&facts, &entries).expect("builds");
    assert_eq!(
        built.activities.len(),
        3,
        "conversation, give and entry runtime pins"
    );
    let prefix = imported.kind_lines.join("\n") + "\n";
    assert!(
        built.kinds_text.starts_with(&prefix),
        "imported kind bytes are unchanged"
    );
    // What every kind of things may hold is said once, beside the lines, and holds for each.
    let hold = format!(
        "{}{}",
        replica::world_model::THINGS_HOLD,
        import_eden::FLOOR
    );
    assert_eq!(built.kinds_text.lines().filter(|l| *l == hold).count(), 1);
    for (name, kind) in &built.rules.kinds {
        let takes = kind.children.contains(import_eden::FLOOR);
        assert!(takes || kind.owner != "thing", "{name}");
    }
    let mut exported = std::collections::BTreeMap::new();
    for line in built.kinds_text.lines() {
        exported.extend(parse_kinds(line).expect("a kind or boot annotation"));
        if let Some(projection) = line.strip_prefix("# souls-boot-activity ") {
            let (target, activity) = projection.split_once(' ').expect("target and activity");
            assert_eq!(exported[target].owner, "place");
            exported.insert(
                activity.to_owned(),
                replica::world_model::Kind {
                    owner: "activity".into(),
                    children: Default::default(),
                    slots: Default::default(),
                    hands: None,
                    fields: Default::default(),
                },
            );
        }
    }
    assert_eq!(
        exported.keys().collect::<Vec<_>>(),
        built.rules.kinds.keys().collect::<Vec<_>>(),
        "exported pins match the runtime, including generated body and runtime activities"
    );
    assert_eq!(exported[&built.body_kind].owner, "family");
    for a in &built.activities {
        assert_eq!(
            exported[a.name.as_str()],
            built.rules.kinds[a.name.as_str()]
        );
    }
    let extended: Vec<_> = built
        .kinds_text
        .lines()
        .filter_map(|l| l.strip_prefix("# souls-boot-body "))
        .collect();
    let ground: Vec<_> = built
        .rules
        .kinds
        .iter()
        .filter(|(n, _)| plain(n) == import_eden::GROUND)
        .collect();
    assert_eq!(extended.len(), ground.len());
    assert!(!extended.is_empty());
    for (name, runtime) in ground {
        assert!(runtime.children.contains("body"));
        let mut projected = exported[name].clone();
        projected.children.insert("body".into());
        for a in &built.activities {
            assert!(built.kinds_text.lines().any(
                |line| line == format!("# souls-boot-activity {name} {}", a.name.as_str())
            ));
            projected.children.insert(plain(a.name.as_str()).to_owned());
        }
        assert_eq!(&projected, runtime, "exact boot admission and Kind parity");
        assert!(
            !exported[name].children.contains("body"),
            "the pinned definition itself was not rewritten"
        );
        assert!(
            extended.contains(&name.as_str()),
            "the exact runtime extension is explicit"
        );
    }
}
