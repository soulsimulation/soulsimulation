use super::*;

fn built() -> Built {
    build(&testworld::generate(1, 0).unwrap().text, &[]).unwrap()
}

/// `h` with its record changed by `f`.
fn header_with(h: &Header, f: impl FnOnce(&mut BTreeMap<u64, Value>)) -> Header {
    let Value::Map(mut m) = decode(h.stored()).unwrap().value else {
        panic!("a header is a map")
    };
    f(&mut m);
    Header::read(&encode(&Value::Map(m)).unwrap()).unwrap()
}

fn kinds_of(h: &Header, f: impl FnOnce(&mut Vec<String>)) -> Header {
    header_with(h, |m| {
        let mut k: Vec<String> = h.kinds.iter().map(|k| k.as_str().to_owned()).collect();
        f(&mut k);
        m.insert(
            6,
            Value::Array(
                k.into_iter()
                    .map(|k| Value::Text(Name::new(&k).unwrap()))
                    .collect(),
            ),
        );
    })
}

/// A pin of `plain` at a made-up revision.
fn pin(plain: &str, byte: u8) -> String {
    format!("{plain}@1220{}", to_hex(&[byte; 32]))
}

/// A part with no effects that names `h`.
fn naming(h: &Header) -> Vec<u8> {
    encode(&Value::Map(
        [
            (1, Value::Bytes(h.hash().to_bytes())),
            (2, Value::Array(Vec::new())),
        ]
        .into(),
    ))
    .unwrap()
}

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("k16-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn owners_of(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, o)| ((*k).to_owned(), (*o).to_owned()))
        .collect()
}

/// `b` with two revisions of `eden:hall` pinned, as Eden's facts have (`core:hall` at 2 and 4).
fn with_two_halls(mut b: Built) -> (Built, String, String) {
    let place = b
        .rules
        .kinds
        .values()
        .find(|k| k.owner == "place")
        .unwrap()
        .clone();
    let (h1, h2) = (pin("eden:hall", 1), pin("eden:hall", 2));
    let mut other = place.clone();
    other.children.insert("hall-two-only".into());
    b.rules.kinds.insert(h1.clone(), place);
    b.rules.kinds.insert(h2.clone(), other);
    b.header = kinds_of(&b.header, |k| k.extend([h1.clone(), h2.clone()]));
    (b, h1, h2)
}

#[test]
fn the_header_the_log_names_is_the_worlds_and_a_world_with_none_keeps_this_builds() {
    let b = built();
    let d = folder("keep");
    let (h, owners) = own_header(&d, &b, std::slice::from_ref(&b.part)).unwrap();
    assert_eq!(h.stored(), b.header.stored());
    assert_eq!(std::fs::read(d.join("header")).unwrap(), b.header.stored());
    assert_eq!(owners, self::owners(&d));
    assert_eq!(
        owners.len(),
        b.header.kinds.len(),
        "every pinned kind's owner"
    );
    // The next start reads it.
    let (again, _) = own_header(&d, &b, std::slice::from_ref(&b.part)).unwrap();
    assert_eq!(again.stored(), b.header.stored());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_header_file_the_log_does_not_name_is_refused_header_mismatch() {
    let b = built();
    let d = folder("tampered");
    let other = kinds_of(&b.header, |k| {
        k.pop();
    });
    std::fs::write(d.join("header"), other.stored()).unwrap();
    let e = own_header(&d, &b, std::slice::from_ref(&b.part)).unwrap_err();
    assert!(e.starts_with("header-mismatch: "), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn another_worlds_header_is_refused_world_identity_mismatch() {
    let b = built();
    let d = folder("identity");
    let lineage = Scope([9; 16]);
    let other = header_with(&b.header, |m| {
        m.insert(3, Value::Bytes(lineage.0.to_vec()));
        m.insert(4, Id::new(lineage, 0).unwrap().to_value());
    });
    std::fs::write(d.join("header"), other.stored()).unwrap();
    let e = own_header(&d, &b, &[naming(&other)]).unwrap_err();
    assert!(e.starts_with("world-identity-mismatch: "), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn no_header_file_and_a_log_naming_another_is_refused_header_missing() {
    let b = built();
    let d = folder("missing");
    let older = kinds_of(&b.header, |k| {
        k.pop();
    });
    let e = own_header(&d, &b, &[naming(&older)]).unwrap_err();
    assert!(e.starts_with("header-missing: "), "{e}");
    assert!(!d.join("header").exists(), "nothing is kept");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_log_compacted_with_no_part_since_keeps_its_header_file() {
    let b = built();
    let d = folder("compacted");
    let older = kinds_of(&b.header, |k| {
        k.pop();
    });
    // With no part, a missing file is not taken on trust.
    let e = own_header(&d, &b, &[]).unwrap_err();
    assert!(
        e.starts_with("header-missing: the log names header none"),
        "{e}"
    );
    std::fs::write(d.join("header"), older.stored()).unwrap();
    let (h, _) = own_header(&d, &b, &[]).unwrap();
    assert_eq!(h.stored(), older.stored());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn this_builds_header_changes_nothing() {
    let mut b = built();
    let (rules, text, header) = (
        b.rules.kinds.clone(),
        b.kinds_text.clone(),
        b.header.clone(),
    );
    adopt(&mut b, header.clone(), &BTreeMap::new());
    assert_eq!(b.rules.kinds, rules);
    assert_eq!(b.kinds_text, text);
    assert_eq!(b.header.stored(), header.stored());
}

#[test]
fn one_of_two_revisions_changed_pairs_only_the_changed_one() {
    let (mut b, h1, h2) = with_two_halls(built());
    let h3 = pin("eden:hall", 3);
    let world = kinds_of(&b.header, |k| {
        k.retain(|k| *k != h2);
        k.push(h3.clone());
    });
    let (one, two) = (b.rules.kinds[&h1].clone(), b.rules.kinds[&h2].clone());
    adopt(&mut b, world.clone(), &owners_of(&[(&h3, "place")]));
    assert_eq!(b.rules.kinds[&h3], two, "the changed revision's rules");
    assert_eq!(b.rules.kinds[&h1], one, "the unchanged one keeps its own");
    assert_eq!(b.header.stored(), world.stored());
}

#[test]
fn both_revisions_changed_are_not_guessed() {
    let (mut b, h1, h2) = with_two_halls(built());
    let (h3, h4) = (pin("eden:hall", 3), pin("eden:hall", 4));
    let world = kinds_of(&b.header, |k| {
        k.retain(|k| *k != h1 && *k != h2);
        k.extend([h3.clone(), h4.clone()]);
    });
    adopt(&mut b, world, &owners_of(&[(&h3, "place"), (&h4, "place")]));
    assert!(!b.rules.kinds.contains_key(&h3) && !b.rules.kinds.contains_key(&h4));
}

#[test]
fn a_revision_owned_otherwise_is_not_paired() {
    let (mut b, _, h2) = with_two_halls(built());
    let h3 = pin("eden:hall", 3);
    let world = kinds_of(&b.header, |k| {
        k.retain(|k| *k != h2);
        k.push(h3.clone());
    });
    adopt(&mut b, world.clone(), &owners_of(&[(&h3, "thing")]));
    assert!(!b.rules.kinds.contains_key(&h3));
    // And with no owners kept, nothing is paired either.
    let (mut b, _, _) = with_two_halls(built());
    adopt(&mut b, world, &BTreeMap::new());
    assert!(!b.rules.kinds.contains_key(&h3));
}

/// #7412: a thing's kind a release brought up (production Eden's washing line, given a slot that hangs linen) is
/// served at the header's pin, which every thing placed before holds; the kinds text's kind lines are this build's.
/// A creator's copy keys those by this build's pins, so the world's pin is no kind of their reading (the copy's
/// admission check then refuses `edit.kind-unknown`, as the showcase's linen was on 0.161). The text now lists the
/// taken kind by both pins, and the copy's reading of it (`take_revisions`) knows the world's pin as this build's
/// kind.
#[test]
fn a_thing_kind_taken_at_the_worlds_revision_is_known_to_a_creators_copy_by_its_pin() {
    let mut b = built();
    let ours = b
        .header
        .kinds
        .iter()
        .map(|k| k.as_str().to_owned())
        .find(|k| b.rules.kinds.get(k).is_some_and(|r| r.owner == "thing"))
        .expect("a thing kind");
    let theirs = pin(plain(&ours), 9);
    let world = kinds_of(&b.header, |k| {
        for n in k.iter_mut().filter(|n| **n == ours) {
            *n = theirs.clone();
        }
    });
    let mut copy = replica::world_model::parse_kinds(&b.kinds_text).unwrap();
    assert!(copy.contains_key(&ours) && !copy.contains_key(&theirs));
    adopt(&mut b, world, &owners_of(&[(&theirs, "thing")]));
    assert_eq!(
        b.rules.kinds[&theirs], b.rules.kinds[&ours],
        "served at the world's pin"
    );
    let line = format!("# souls-kind-taken {theirs} {ours}");
    assert!(b.kinds_text.lines().any(|l| l == line), "{line}");
    // The cause: the text's kind lines alone give the copy no kind of the world's pin.
    let lines = replica::world_model::parse_kinds(&b.kinds_text).unwrap();
    assert!(
        !lines.contains_key(&theirs),
        "the kind lines are this build's"
    );
    replica::world_model::take_revisions(&b.kinds_text, &mut copy).unwrap();
    assert_eq!(copy[&theirs], copy[&ours], "the copy knows the world's pin");
}

/// #9029: a world resumed after the definition of an entry its things borrow changed (a tray's, borrowed by a
/// shelf of no places of its own). [`adopt`] serves the world's pin with this build's definition and keeps this
/// build's pin, so the rules a commit is judged by hold the tray under two pins, equal. A tag made into the shelf's
/// borrowed tags' place commits, as the write takes it; before, the commit found two kinds for the borrowed name,
/// none borrowed, and refused it `child-not-admitted`. The jars' place still refuses the tag (the control).
#[test]
fn i9029_a_resumed_worlds_changed_entry_keeps_the_places_a_thing_borrows_at_the_commit() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Part, Rest};
    use replica::pose::{Pose, Quat, Support};
    let facts = testworld::generate(1, 0).expect("test world").text;
    let front = r#""points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
            "geometry": { "bounds_mm": [1000, 900, 400] }"#;
    let entry = |kind: &str, rest: &str| {
        (
            kind.to_owned(),
            json::parse(&format!(
                r#"{{ "format": "souls-entry/1", "kind": "{kind}", "owner": "thing", {front}{rest} }}"#
            ))
            .expect("an entry"),
        )
    };
    let entries = [
        entry(
            "trial:tray",
            r#", "slots": {
                "jars": { "admits": "thing", "kinds": ["trial:jar"], "most": 1, "at_mm": [300, 800, 0],
                  "stand": "front" },
                "tags": { "admits": "thing", "kinds": ["trial:tag"], "most": 1, "at_mm": [-300, 800, 0],
                  "stand": "front" } }"#,
        ),
        entry("trial:shelf", ""),
        entry("trial:tag", ""),
    ];
    let mut b = build(&facts, &entries).expect("builds");
    let pinned = |b: &Built, p: &str| {
        b.header
            .kinds
            .iter()
            .map(|k| k.as_str().to_owned())
            .find(|k| plain(k) == p)
            .unwrap_or_else(|| panic!("{p} pinned"))
    };
    let (ours, shelf, tag) = (
        pinned(&b, "trial:tray"),
        pinned(&b, "trial:shelf"),
        pinned(&b, "trial:tag"),
    );
    let slot_of = |taken: &str| {
        *b.rules.kinds[&ours]
            .slots
            .iter()
            .find(|(_, l)| l.contains(taken))
            .unwrap_or_else(|| panic!("a place for {taken}"))
            .0
    };
    let (jars, tags) = (slot_of("trial:jar"), slot_of("trial:tag"));
    // The world was seeded when the tray's entry read otherwise: its header pins the tray at another revision.
    let theirs = pin("trial:tray", 9);
    let world = kinds_of(&b.header, |k| {
        for n in k.iter_mut().filter(|n| **n == ours) {
            *n = theirs.clone();
        }
    });
    adopt(&mut b, world.clone(), &owners_of(&[(&theirs, "thing")]));
    assert_eq!(
        b.rules.kinds[&theirs], b.rules.kinds[&ours],
        "the tray's two pins, one definition"
    );
    let ground = b
        .rules
        .kinds
        .iter()
        .find(|(k, r)| {
            r.owner == "place"
                && r.children.contains("thing")
                && world.kinds.iter().any(|w| w.as_str() == k.as_str())
        })
        .map(|(k, _)| k.clone())
        .expect("a ground that takes things");
    let root = world.zone;
    let id = |n: u64| Id::new(Scope([0x6c; 16]), n).unwrap();
    let pose = |node: Id, slot: Option<u64>| Pose {
        frame: Frame { node, slot },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: if slot.is_some() {
            Support::Slot
        } else {
            Support::None
        },
    };
    let create = |node: Id, kind: &str, at: Pose, fields: BTreeMap<u64, Value>| Change::Create {
        node,
        kind: Name::new(kind).unwrap(),
        pose: at,
        audience: Audience::Everyone,
        fields,
    };
    let commit = |tree: &mut replica::tree::Tree, on: Id, changes: Vec<Change>| {
        let effect = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: on,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        };
        let part = Part::read(
            &encode(&Value::Map(
                [
                    (1, Value::Bytes(world.hash().to_bytes())),
                    (2, Value::Array(vec![effect.to_value()])),
                ]
                .into(),
            ))
            .unwrap(),
        )
        .unwrap();
        tree.commit(&world, &part, &b.rules)
    };
    let mut tree = replica::tree::Tree::start(root, Name::new(&ground).unwrap());
    // The shelf borrows the tray's entry by its plain name (field 27), as an imported map row does.
    let borrows = BTreeMap::from([(27, Value::Text(Name::new("trial:tray").unwrap()))]);
    commit(
        &mut tree,
        root,
        vec![create(id(1), &shelf, pose(root, None), borrows)],
    )
    .expect("the shelf");
    // #9050: God Mode's check (`edit::check`, by the world's loaded kinds, as `serve` gives them) takes a tag into
    // the shelf's borrowed tags' place as the commit does, and refuses one into its jars' place.
    let god_mode = |tree: &replica::tree::Tree, slot: u64| {
        let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
        let copy = replica::apply::Replica::restored(world.clone(), tree.frozen(), 1);
        let edit = replica::edit::Edit {
            intent: Id::new(Scope([0x11; 16]), 1).unwrap(),
            actor: Actor::Creator(creator),
            planned: copy.version(),
            ops: vec![replica::edit::Op::Place {
                name: 1,
                kind: Name::new(&tag).unwrap(),
                parent: replica::edit::Ref::Node(id(1)),
                at: replica::edit::Spot {
                    slot: Some(slot),
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                },
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }],
            claim: None,
        };
        let world = replica::edit::World {
            creator,
            kinds: b.rules.kinds.clone(),
        };
        replica::edit::check(edit, &copy, &world).map(|_| ())
    };
    assert_eq!(
        god_mode(&tree, tags),
        Ok(()),
        "God Mode puts a tag into the borrowed tags' place"
    );
    let refused = god_mode(&tree, jars).expect_err("the jars' place");
    assert_eq!(refused.name, "edit.child-not-admitted", "{refused:?}");
    assert_eq!(
        commit(
            &mut tree,
            id(1),
            vec![create(
                id(2),
                &tag,
                pose(id(1), Some(tags)),
                BTreeMap::new()
            )]
        ),
        Ok(()),
        "a tag into the shelf's borrowed tags' place"
    );
    let refused = commit(
        &mut tree,
        id(1),
        vec![create(
            id(3),
            &tag,
            pose(id(1), Some(jars)),
            BTreeMap::new(),
        )],
    )
    .expect_err("the jars' place");
    assert_eq!(refused.name, "child-not-admitted", "{refused:?}");
}

/// #9078 (#9050 before it): a fork whose header pins `holder`'s entry by a revision an older build read otherwise,
/// the kept line's place for `fits` taking `other` in its stead. [`kept_revisions`] takes the pin. A thing of the
/// fork's pin (the place its own) and a thing of `borrower`, of no places of its own, borrowing `holder`'s entry
/// (field 27, the place borrowed, as an imported map row does) are each given a `fits` and an `other` in that
/// place, and each put is asked of every judge of what a place admits:
/// - the write: its put check (`place_takes`) and its last check (`Structure::admits`), rules read from the
///   world's entries as this build reads them;
/// - the commit, by the world's loaded rules;
/// - the world's edit check (God Mode's `edit::check`, by the loaded kinds, as `serve` gives them);
/// - a creator's copy: the same check by the kinds the start serves (`world.kinds`), read as the client reads them
///   (each kind line, then its `# souls-kind-taken` lines, `take_revisions`). The client's own `editCheck` is
///   asked of a text of this shape in `replica`'s `editCheckForked` vectors.
///
/// Every judge answers every put alike, and by this build's reading: `fits` taken, `other` refused
/// `child-not-admitted`. Before, the commit, the world's edit check and the creator's copy judged the fork's own
/// thing by the kept reading (the fork's tray took a jar and refused a tag), the write by this build's.
fn fork_judged(
    facts: &str,
    entries: &[(String, Json)],
    holder: &str,
    borrower: &str,
    fits: &str,
    other: &str,
) {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Part, Rest};
    use replica::pose::{Pose, Quat, Support};
    let mut b = build(facts, entries).expect("builds");
    let pinned = |b: &Built, p: &str| {
        b.header
            .kinds
            .iter()
            .map(|k| k.as_str().to_owned())
            .find(|k| plain(k) == p)
            .unwrap_or_else(|| panic!("{p} pinned"))
    };
    let (ours, lender, fit, odd) = (
        pinned(&b, holder),
        pinned(&b, borrower),
        pinned(&b, fits),
        pinned(&b, other),
    );
    let takes = |k: &replica::world_model::Kind, slot: u64, p: &str| {
        k.slots
            .get(&slot)
            .is_some_and(|l| l.iter().any(|n| plain(n) == p))
    };
    let slot = *b.rules.kinds[&ours]
        .slots
        .iter()
        .find(|(_, l)| l.iter().any(|n| plain(n) == fits))
        .unwrap_or_else(|| panic!("a place of {holder} for {fits}"))
        .0;
    assert!(
        !takes(&b.rules.kinds[&ours], slot, other),
        "this build's place {slot} takes no {other}"
    );
    assert!(
        b.rules.kinds[&lender].slots.is_empty(),
        "{borrower} has no places of its own"
    );
    // The fork was made when an older build read the unchanged entry otherwise: its kinds text keeps that reading,
    // whose place takes `other`, not `fits`, and its header pins the holder by that reading's revision.
    let line = b
        .kinds_text
        .lines()
        .find(|l| {
            parse_kinds(l)
                .ok()
                .and_then(|k| k.into_keys().next())
                .is_some_and(|n| n == ours)
        })
        .expect("the holder's line")
        .replace(&fit, other)
        .replace(&format!("\"{fits}\""), &format!("\"{other}\""));
    let (theirs, kept) = parse_kinds(&line)
        .expect("the kept line reads")
        .into_iter()
        .next()
        .expect("its kind");
    assert_ne!(theirs, ours, "another revision");
    assert!(
        takes(&kept, slot, other) && !takes(&kept, slot, fits),
        "the kept reading's place {slot} takes {other}, not {fits}: {line}"
    );
    let world = kinds_of(&b.header, |k| {
        for n in k.iter_mut().filter(|n| **n == ours) {
            *n = theirs.clone();
        }
    });
    let taken = kept_revisions(&format!("{line}\n"), &world, &mut b);
    assert_eq!(taken.len(), 1, "the fork's {holder} is kept: {line}");
    let ground = b
        .rules
        .kinds
        .iter()
        .find(|(k, r)| {
            r.owner == "place"
                && r.children.contains("thing")
                && world.kinds.iter().any(|w| w.as_str() == k.as_str())
        })
        .map(|(k, _)| k.clone())
        .expect("a ground that takes things");
    let root = world.zone;
    let id = |n: u64| Id::new(Scope([0x6c; 16]), n).unwrap();
    let pose = |node: Id, slot: Option<u64>| Pose {
        frame: Frame { node, slot },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: if slot.is_some() {
            Support::Slot
        } else {
            Support::None
        },
    };
    let create = |node: Id, kind: &str, at: Pose, fields: BTreeMap<u64, Value>| Change::Create {
        node,
        kind: Name::new(kind).unwrap(),
        pose: at,
        audience: Audience::Everyone,
        fields,
    };
    let part = |tree: &replica::tree::Tree, on: Id, changes: Vec<Change>| {
        let effect = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: on,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        };
        Part::read(
            &encode(&Value::Map(
                [
                    (1, Value::Bytes(world.hash().to_bytes())),
                    (2, Value::Array(vec![effect.to_value()])),
                ]
                .into(),
            ))
            .unwrap(),
        )
        .unwrap()
    };
    // The write's rules: the world's entries, read as this build reads them.
    let write = sim::structure::Structure::from_entries(&json::Value::Obj(entries.to_vec()));
    // A creator's copy's kinds: the served text's kind lines, then its kinds taken at the world's revision.
    let mut client: BTreeMap<String, replica::world_model::Kind> = b
        .kinds_text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| parse_kinds(l).ok())
        .flatten()
        .collect();
    replica::world_model::take_revisions(&b.kinds_text, &mut client).expect("taken lines");
    let mut tree = replica::tree::Tree::start(root, Name::new(&ground).unwrap());
    let borrows = BTreeMap::from([(27, Value::Text(Name::new(holder).unwrap()))]);
    let mut n = 0;
    let mut answers = Vec::new();
    for (whose, holder_kind, fields) in [
        ("own", theirs.as_str(), BTreeMap::new()),
        ("borrowed", lender.as_str(), borrows),
    ] {
        for (put, wanted) in [(&fit, None), (&odd, Some("child-not-admitted"))] {
            n += 3;
            let (on, thing, loose) = (id(n), id(n + 1), id(n + 2));
            let made = part(
                &tree,
                root,
                vec![
                    create(on, holder_kind, pose(root, None), fields.clone()),
                    create(loose, put, pose(root, None), BTreeMap::new()),
                ],
            );
            tree.commit(&world, &made, &b.rules)
                .expect("the holder and a loose thing");
            let into = part(
                &tree,
                on,
                vec![create(thing, put, pose(on, Some(slot)), BTreeMap::new())],
            );
            let edit = |kinds: &BTreeMap<String, replica::world_model::Kind>| {
                let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
                let copy = replica::apply::Replica::restored(world.clone(), tree.frozen(), 1);
                let edit = replica::edit::Edit {
                    intent: Id::new(Scope([0x11; 16]), n).unwrap(),
                    actor: Actor::Creator(creator),
                    planned: copy.version(),
                    ops: vec![replica::edit::Op::Place {
                        name: 1,
                        kind: Name::new(put).unwrap(),
                        parent: replica::edit::Ref::Node(on),
                        at: replica::edit::Spot {
                            slot: Some(slot),
                            position: Vec3::ZERO,
                            orientation: Quat::IDENTITY,
                            support: Support::Slot,
                        },
                        audience: Audience::Everyone,
                        fields: BTreeMap::new(),
                    }],
                    claim: None,
                };
                let world = replica::edit::World {
                    creator,
                    kinds: kinds.clone(),
                };
                replica::edit::check(edit, &copy, &world)
                    .err()
                    .map(|r| r.name.strip_prefix("edit.").unwrap_or(r.name))
            };
            let judged = [
                (
                    "the write's put check",
                    sim::forms::amounts::place_takes(&tree, write.takes(), loose, on, slot)
                        .map(|r| r.name),
                ),
                (
                    "the write's last check",
                    write.admits(&tree, &into.effects).err().map(|r| r.name),
                ),
                ("the world's edit check", edit(&b.rules.kinds)),
                ("a creator's copy", edit(&client)),
                // Last: a put it takes is in the tree after it.
                (
                    "the commit",
                    tree.commit(&world, &into, &b.rules).err().map(|r| r.name),
                ),
            ];
            for (judge, got) in judged {
                answers.push(format!(
                    "{holder} {whose} place {slot}, {}: {judge} {}{}",
                    plain(put),
                    got.unwrap_or("ok"),
                    if got == wanted { "" } else { " WRONG" }
                ));
            }
        }
    }
    println!("{}", answers.join("\n"));
    let wrong: Vec<&String> = answers.iter().filter(|a| a.ends_with(" WRONG")).collect();
    assert!(
        wrong.is_empty(),
        "every judge reads the entry as this build does (a fit taken, the other refused): {wrong:#?}"
    );
    // The served text keeps the kept line for the next start, never as a kind line, and reads the pin as this
    // build's revision.
    assert!(
        b.kinds_text
            .lines()
            .any(|l| l == format!("{KEPT_LINE}{line}"))
    );
    assert!(!b.kinds_text.lines().any(|l| l == line));
    assert!(
        b.kinds_text
            .lines()
            .any(|l| l == format!("# souls-kind-taken {theirs} {ours}"))
    );
}

/// #9078: the judges of what a place admits in a fork that keeps an old reading of a tray's entry
/// ([`fork_judged`]): #9029's tray, shelf, tag and jar.
#[test]
fn i9078_a_forks_kept_entry_is_read_one_way_by_every_judge_of_a_place() {
    let facts = testworld::generate(1, 0).expect("test world").text;
    let front = r#""points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
            "geometry": { "bounds_mm": [1000, 900, 400] }"#;
    let entry = |kind: &str, rest: &str| {
        (
            kind.to_owned(),
            json::parse(&format!(
                r#"{{ "format": "souls-entry/1", "kind": "{kind}", "owner": "thing", {front}{rest} }}"#
            ))
            .expect("an entry"),
        )
    };
    let entries = [
        entry(
            "trial:tray",
            r#", "slots": {
                "jars": { "admits": "thing", "kinds": ["trial:jar"], "most": 1, "at_mm": [300, 800, 0],
                  "stand": "front" },
                "tags": { "admits": "thing", "kinds": ["trial:tag"], "most": 1, "at_mm": [-300, 800, 0],
                  "stand": "front" } }"#,
        ),
        entry("trial:shelf", ""),
        entry("trial:tag", ""),
        entry("trial:jar", ""),
    ];
    fork_judged(
        &facts,
        &entries,
        "trial:tray",
        "trial:shelf",
        "trial:tag",
        "trial:jar",
    );
}

/// #9078: a kept pin is read as this build's revision only one to one and owned alike. A kept tray owned as a place
/// (this build's is a thing), and a header that pins two kept revisions of the tray, each keep their kept readings:
/// their lines served as kind lines, none taken as this build's revision.
#[test]
fn i9078_a_kept_pin_is_read_as_this_builds_only_one_to_one_and_owned_alike() {
    let facts = testworld::generate(1, 0).expect("test world").text;
    let tray = json::parse(
        r#"{ "format": "souls-entry/1", "kind": "trial:tray", "owner": "thing",
            "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
            "geometry": { "bounds_mm": [1000, 900, 400] },
            "slots": { "tags": { "admits": "thing", "kinds": ["trial:tray"], "most": 1, "at_mm": [0, 800, 0],
              "stand": "front" } } }"#,
    )
    .expect("an entry");
    let fresh = || build(&facts, &[("trial:tray".to_owned(), tray.clone())]).expect("builds");
    let b = fresh();
    let ours = b
        .header
        .kinds
        .iter()
        .map(|k| k.as_str().to_owned())
        .find(|k| plain(k) == "trial:tray")
        .expect("the tray pinned");
    let line = b
        .kinds_text
        .lines()
        .find(|l| {
            parse_kinds(l)
                .ok()
                .and_then(|k| k.into_keys().next())
                .is_some_and(|n| n == ours)
        })
        .expect("the tray's line")
        .to_owned();
    let pin = |l: &str| parse_kinds(l).unwrap().into_keys().next().unwrap();
    let changed = |from: &str, to: &str| {
        let l = line.replacen(from, to, 1);
        assert_ne!(l, line, "{from} is in the tray's line: {line}");
        l
    };
    let place = changed("2: \"thing\"", "2: \"place\"");
    let (a, z) = (
        changed("[\"trial:tray\"]", "[\"trial:a\"]"),
        changed("[\"trial:tray\"]", "[\"trial:z\"]"),
    );
    for (case, kept) in [
        ("owned otherwise", vec![place]),
        ("two kept revisions", vec![a, z]),
    ] {
        let pins: Vec<String> = kept.iter().map(|l| pin(l)).collect();
        assert!(pins.iter().all(|p| *p != ours), "{case}: other revisions");
        let world = kinds_of(&b.header, |k| {
            k.retain(|n| *n != ours);
            k.extend(pins.iter().cloned());
        });
        let mut b = fresh();
        let text: String = kept.iter().map(|l| format!("{l}\n")).collect();
        let taken = kept_revisions(&text, &world, &mut b);
        assert_eq!(taken.len(), kept.len(), "{case}: every kept pin taken");
        for (l, p) in kept.iter().zip(&pins) {
            // As kept, and it may hold a floor like every kind of things.
            let mut as_kept = parse_kinds(l).unwrap();
            replica::world_model::things_admit(&mut as_kept, import_eden::FLOOR);
            assert_eq!(
                b.rules.kinds[p], as_kept[p],
                "{case}: {p} keeps its kept reading"
            );
            assert!(
                b.kinds_text.lines().any(|t| t == l),
                "{case}: its line is a kind line"
            );
        }
        assert!(
            !b.kinds_text
                .lines()
                .any(|t| t.starts_with("# souls-kind-taken ") || t.starts_with(KEPT_LINE)),
            "{case}: none is taken as this build's revision"
        );
    }
}

/// #9078 on a real assembly that is no rack: the repository's shade site (`content/kinds/carpentry`), whose bent's
/// place an older build is taken to have read as a rail's; a shade cloth borrows the site's entry.
#[test]
fn i9078_a_forks_kept_shade_site_is_read_one_way_by_every_judge_of_a_place() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    entries(Path::new(&format!("{root}/content/kinds")), &mut found).expect("entries");
    let facts = testworld::generate(1, 0).expect("test world").text;
    fork_judged(
        &facts,
        &found,
        "mars:shade_site",
        "mars:shade_cloth",
        "mars:timber_bent",
        "mars:timber_rail",
    );
}

#[test]
fn a_changed_activity_is_made_and_offered_by_the_worlds_pin() {
    let mut b = built();
    let ours = b.activities[0].name.as_str().to_owned();
    let theirs = pin(plain(&ours), 7);
    let world = kinds_of(&b.header, |k| {
        for n in k.iter_mut().filter(|n| **n == ours) {
            *n = theirs.clone();
        }
    });
    let text = b.kinds_text.clone();
    adopt(&mut b, world, &owners_of(&[(&theirs, "activity")]));
    assert_eq!(b.activities[0].name.as_str(), theirs);
    assert_eq!(b.rules.kinds[&theirs], b.rules.kinds[&ours]);
    assert!(
        b.kinds_text
            .lines()
            .any(|l| l.starts_with("# souls-boot-activity ") && l.ends_with(&theirs)),
        "the boot activity lines name the world's pin"
    );
    // Everything else, kind lines and boot targets included, is as this build wrote it.
    assert_eq!(b.kinds_text, text.replace(&ours, &theirs));
}

/// #12025: a fork's start takes an activity whose roles changed since by the pin its kinds text names, and by no
/// other: the start after it finds the same.
#[test]
fn i12025_a_changed_activity_is_a_forks_by_the_pin_its_kinds_text_names() {
    let ours = built().activities[0].name.as_str().to_owned();
    let theirs = pin(plain(&ours), 7);
    let world = kinds_of(&built().header, |k| {
        for n in k.iter_mut().filter(|n| **n == ours) {
            *n = theirs.clone();
        }
    });
    let kept = built().kinds_text.replace(&ours, &theirs);
    let mut text = kept.clone();
    for start in ["the first start", "the next"] {
        let mut b = built();
        let taken = kept_revisions(&text, &world, &mut b);
        assert_eq!(
            taken.iter().map(Name::as_str).collect::<Vec<_>>(),
            [&theirs],
            "{start}"
        );
        assert_eq!(b.activities[0].name.as_str(), theirs, "{start}");
        assert_eq!(b.rules.kinds[&theirs], b.rules.kinds[&ours], "{start}");
        assert_eq!(b.kinds_text, kept, "{start}: only the pin is another");
        text = b.kinds_text;
    }
    // A text that does not name it proves nothing.
    let mut b = built();
    assert!(kept_revisions(&built().kinds_text, &world, &mut b).is_empty());
    assert_eq!(b.activities[0].name.as_str(), ours);
}

/// #4954: a kind the release added (the header pins no revision of it) is defined; a new revision of a kind the
/// header pins, which `adopt` leaves unpaired (owned otherwise), is not, though an entry names it: defining it would
/// write a second revision of the header's kind into the world's history for good.
#[test]
fn only_a_kind_the_header_pins_no_revision_of_is_defined_as_added() {
    let (mut b, _, h2) = with_two_halls(built());
    let wave = pin("eden:wave", 5);
    let place = b.rules.kinds[&h2].clone();
    b.rules.kinds.insert(wave.clone(), place);
    b.header = kinds_of(&b.header, |k| k.push(wave.clone()));
    let h3 = pin("eden:hall", 3);
    let world = kinds_of(&b.header, |k| {
        k.retain(|k| *k != h2 && *k != wave);
        k.push(h3.clone());
    });
    adopt(&mut b, world.clone(), &owners_of(&[(&h3, "thing")]));
    assert_eq!(b.anew, vec![h2.clone(), wave.clone()], "both unpaired");
    let copy = Replica::start(world.stored()).unwrap();
    let entry = |k: &str| {
        (
            k.to_owned(),
            json::parse(&format!("{{\"kind\": \"{k}\"}}")).unwrap(),
        )
    };
    let define = added_kinds(
        &mut b,
        copy.tree(),
        &[entry("eden:hall"), entry("eden:wave")],
    );
    let names: Vec<&str> = define.iter().map(Name::as_str).collect();
    assert_eq!(names, [wave.as_str()], "the added kind alone");
    assert_eq!(
        b.anew,
        vec![h2],
        "the header's kind's revision stays unmade"
    );
    assert!(!b.rules.kinds.contains_key(&h3));
}

#[test]
fn release_bindings_keep_runtime_entries_at_exact_new_and_adopted_pins() {
    let mut b = built();
    let kind = b
        .rules
        .kinds
        .values()
        .find(|k| k.owner == "thing")
        .unwrap()
        .clone();
    let names = ["eden:party", "eden:indexing_head"];
    let entries: Vec<_> = names.iter().map(|name| ((*name).to_owned(), json::parse(&format!(
        r#"{{"format":"souls-entry/1","kind":"{name}","forms":{{"current_only":{{}}}}}}"#)).unwrap())).collect();
    let pins: Vec<_> = names.iter().map(|name| pin(name, 5)).collect();
    for full in &pins {
        b.rules.kinds.insert(full.clone(), kind.clone());
    }
    let fresh: Vec<_> = pins.iter().map(|p| Name::new(p).unwrap()).collect();
    let record = served_kind_bindings(&b, vec![], &fresh, &entries);
    for (full, (_, entry)) in pins.iter().zip(&entries) {
        assert_eq!(record.get("bindings").unwrap().get(full), Some(entry));
    }
    let old = pin(names[0], 7);
    b.rules.kinds.insert(old.clone(), kind);
    renamed(&mut b, &BTreeMap::from([(pins[0].clone(), old.clone())]));
    let adopted = served_kind_bindings(&b, vec![(old.clone(), true)], &[], &entries);
    assert_eq!(
        adopted.get("bindings").unwrap().get(&old),
        Some(&entries[0].1)
    );
    assert!(adopted.get("bindings").unwrap().get(&pins[0]).is_none());
    // Later edits of ordinary files cannot change the record's embedded rules.
    let mut changed = entries.clone();
    changed[0].1 = json::parse(r#"{"forms":{"wrong_only":{}}}"#).unwrap();
    assert_eq!(
        adopted.get("bindings").unwrap().get(&old),
        Some(&entries[0].1)
    );
    for definitions in [
        vec![(old.clone(), false)],
        vec![(old.clone(), true), (pins[0].clone(), true)],
    ] {
        assert!(
            served_kind_bindings(&b, definitions, &[], &entries)
                .get("bindings")
                .unwrap()
                .obj()
                .unwrap()
                .is_empty()
        );
    }
    b.anew.push(old.clone());
    assert!(
        served_kind_bindings(&b, vec![(old, true)], &[], &entries)
            .get("bindings")
            .unwrap()
            .obj()
            .unwrap()
            .is_empty()
    );
}

/// A kind as two builds make it (#7715): this build's pin, the fork's, the fork's kept line and this build's line.
type Revisions = (String, String, String, String);

/// A fork made on a build that read two of its kinds otherwise than this build (#7715): a thing kind with slots
/// given none (as before #7669 a kind whose facts gave it no slots took none of its entry's), and the ground with
/// one more section. Its kept kinds text, the header pinning those revisions and `boot` as the fork wrote them.
/// Returns the folder, the header, and for the thing and the ground: this build's pin, the fork's, the kept line
/// and this build's line.
fn forked_on_another_build(tag: &str) -> (PathBuf, Header, [Revisions; 2]) {
    let now = built();
    let one = |l: &str| parse_kinds(l).ok()?.into_iter().next();
    let thing = now
        .kinds_text
        .lines()
        .find(|l| {
            one(l).is_some_and(|(_, k)| k.owner == "thing" && !k.slots.is_empty())
                && l.matches("6: {").count() == 1
        })
        .expect("a thing kind with slots");
    let at = thing.find("6: {").unwrap();
    let close = at + thing[at..].find('}').unwrap();
    let old_thing = format!("{}6: {{}}{}", &thing[..at], &thing[close + 1..]);
    let ground = now
        .kinds_text
        .lines()
        .find(|l| one(l).is_some_and(|(k, _)| plain(&k) == import_eden::GROUND))
        .expect("the ground");
    let old_ground = format!(
        "{}, 19: \"before\"}}",
        ground.trim_end().strip_suffix('}').unwrap()
    );
    let pairs = [(thing, old_thing), (ground, old_ground)].map(|(ours, theirs)| {
        let pin = |l: &str| one(l).unwrap().0;
        (pin(ours), pin(&theirs), theirs, ours.to_owned())
    });
    let kept: String = now
        .kinds_text
        .lines()
        .map(|l| {
            let kept = pairs.iter().find(|p| p.3 == l).map_or(l, |p| p.2.as_str());
            format!("{kept}\n")
        })
        .collect();
    let header = kinds_of(&now.header, |k| {
        for (ours, theirs, ..) in &pairs {
            assert_ne!(ours, theirs, "another revision");
            for p in k.iter_mut().filter(|p| *p == ours) {
                p.clone_from(theirs);
            }
        }
    });
    let d = folder(tag);
    std::fs::write(d.join("facts.json"), b"{}").unwrap();
    std::fs::write(d.join("boot"), public_boot(&d, &header).unwrap()).unwrap();
    std::fs::write(d.join(KEPT_KINDS), &kept).unwrap();
    (d, header, pairs)
}

/// #7715: a fork made on a build that makes two kinds by one revision, started on a build that makes those
/// unchanged entries' kinds by another, takes the fork's pins from its kept kinds text: the start takes them
/// (before, `served-fork-support-mismatch: the world's header pins …, which this build does not make`). #9078: each
/// is read as this build's revision of its entry, its rules that revision's, so placing a thing in a slot only this
/// build's revision has is admitted (the kept line's has no such slot); the ground keeps what this build adds to it
/// (a body, each activity); the kinds text it serves holds this build's lines, each kept line as a comment and each
/// pin taken as this build's revision; and the next start, reading that text, takes them again.
#[test]
fn a_fork_serves_a_pin_this_build_makes_otherwise_from_its_kept_line() {
    let (d, header, [thing, ground]) = forked_on_another_build("fork-kept");
    for start in ["the first start on this build", "the next start"] {
        let mut b = built();
        fork_kinds(&d, &header, &mut b).unwrap_or_else(|e| panic!("{start}: {e}"));
        let slot = *built().rules.kinds[&thing.0].slots.keys().next().unwrap();
        let kept = parse_kinds(&thing.2).unwrap();
        assert!(
            !kept[&thing.1].slots.contains_key(&slot),
            "{start}: the kept thing has no slot {slot}"
        );
        for (ours, theirs, ..) in [&thing, &ground] {
            assert_eq!(
                b.rules.kinds[theirs], b.rules.kinds[ours],
                "{start}: {theirs} is read as {ours}"
            );
        }
        let placed = refusal_placing(&b.rules.kinds, &ground.1, &thing.1, slot, &thing.1);
        assert_eq!(placed, None, "{start}: the fork's thing has slot {slot}");
        let g = &b.rules.kinds[&ground.1];
        assert!(
            g.children.contains("body"),
            "{start}: the ground takes a body"
        );
        for a in &b.activities {
            assert!(
                g.children.contains(plain(a.name.as_str())),
                "{start}: the ground takes {}",
                a.name.as_str()
            );
        }
        for (ours, theirs, kept, ours_line) in [&thing, &ground] {
            let has = |want: &str| b.kinds_text.lines().any(|l| l == want);
            assert!(has(&format!("{KEPT_LINE}{kept}")), "{start}: {theirs}");
            assert!(!has(kept), "{start}: {theirs} is no kind line");
            assert!(has(ours_line), "{start}: {ours}");
            assert!(
                has(&format!("# souls-kind-taken {theirs} {ours}")),
                "{start}: {theirs} taken as {ours}"
            );
        }
        assert!(
            parse_kinds(&b.kinds_text)
                .unwrap()
                .keys()
                .eq(parse_kinds(&built().kinds_text).unwrap().keys()),
            "{start}: the served text's kind lines are this build's"
        );
        // A creator's copy reads each pin as the world does.
        let mut copy = parse_kinds(&b.kinds_text).unwrap();
        replica::world_model::take_revisions(&b.kinds_text, &mut copy).unwrap();
        assert_eq!(
            copy[&thing.1],
            parse_kinds(&thing.3).unwrap()[&thing.0],
            "{start}"
        );
        // As the start writes it.
        std::fs::write(d.join(KEPT_KINDS), &b.kinds_text).unwrap();
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// #8951: the start's line names a plain name two of the rules' kinds hold, for the entries' kinds and the loaded
/// kinds alike, and says nothing of rules where each plain name has one kind.
#[test]
fn i8951_the_start_names_shared_plain_names_of_either_rule_set() {
    let kinds =
        parse_kinds("{1: \"t:tray\", 2: \"thing\"}\n{1: \"t:tag\", 2: \"thing\"}").expect("kinds");
    let mut loaded = replica::tree::Rules {
        kinds: kinds.clone(),
        ..Default::default()
    };
    assert_eq!(shared_line("loaded kinds", &loaded), None);
    let tray = kinds
        .iter()
        .find(|(n, _)| plain(n) == "t:tray")
        .expect("the tray")
        .1
        .clone();
    loaded.kinds.insert("t:tray@other".to_owned(), tray);
    assert_eq!(
        shared_line("loaded kinds", &loaded).as_deref(),
        Some("loaded kinds sharing a plain name: [t:tray]")
    );
    assert_eq!(
        shared_line("kinds", &replica::tree::Rules::of_kinds(loaded.kinds)).as_deref(),
        Some("kinds sharing a plain name: [t:tray]")
    );
}

/// #8951: on the Mars template's real facts, with the repository's entries, the kinds a world loads hold one kind
/// alone of the plain name each thing borrows (field 27, a Mars planter's Eden entry): a commit finds the borrowed
/// entry's places as the write does. Each borrowed name and its count of things is printed. Needs the facts file
/// `tests/mars.rs` names (`MARS_FACTS` names another): `cargo test --release -p worldd --bin worldd i8951_a_mars
/// -- --ignored --nocapture` from `v2/`.
#[test]
#[ignore = "needs the Mars template's facts file (see tests/mars.rs)"]
fn i8951_a_mars_worlds_loaded_kinds_hold_each_borrowed_entrys_kind() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let path = std::env::var("MARS_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/mars-two.facts.json"));
    let facts = std::fs::read_to_string(&path).expect("the Mars facts file");
    let mut found = Vec::new();
    entries(Path::new(&format!("{root}/content/kinds")), &mut found).expect("entries");
    let built = build(&facts, &found).expect("builds");
    let part = replica::effects::Part::read(&built.part).expect("the import's part");
    let mut borrowed: BTreeMap<String, usize> = BTreeMap::new();
    for e in &part.effects {
        if let replica::effects::Body::Changes(cs) = &e.body {
            for c in cs {
                if let replica::effects::Change::Create { fields, .. } = &c.change
                    && let Some(Value::Text(entry)) = fields.get(&27)
                {
                    *borrowed.entry(entry.as_str().to_owned()).or_default() += 1;
                }
            }
        }
    }
    assert!(!borrowed.is_empty(), "no thing on Mars borrows an entry");
    let held = |name: &str| {
        built
            .rules
            .kinds
            .keys()
            .filter(|k| plain(k) == plain(name))
            .count()
    };
    let things: usize = borrowed.values().sum();
    println!(
        "{things} things borrow {} entries: {}",
        borrowed.len(),
        borrowed
            .iter()
            .map(|(n, c)| format!("{n} x{c} ({} loaded)", held(n)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let not_one: Vec<String> = borrowed
        .keys()
        .filter(|n| held(n) != 1)
        .map(|n| format!("{n}: {} loaded kinds", held(n)))
        .collect();
    assert!(
        not_one.is_empty(),
        "borrowed entries not held by one loaded kind: {not_one:?}"
    );
    // A plain name two loaded kinds share (on Mars today, `eden:window`) finds nothing a thing borrows: said at
    // start, and no borrowed entry may be one of them.
    println!("{:?}", shared_line("loaded kinds", &built.rules));
    let shared = built.rules.shared();
    let borrowed_shared: Vec<&String> = borrowed
        .keys()
        .filter(|n| shared.contains(&plain(n)))
        .collect();
    assert!(
        borrowed_shared.is_empty(),
        "borrowed entries whose plain name two loaded kinds share: {borrowed_shared:?}"
    );
}

/// The refusal's name, if any, of a world holding a root of kind `root`, a thing of kind `parent` under it, and a
/// thing of kind `child` in its slot `slot`, loaded through the commit's checks with `kinds`.
fn refusal_placing(
    kinds: &BTreeMap<String, replica::world_model::Kind>,
    root: &str,
    parent: &str,
    slot: u64,
    child: &str,
) -> Option<String> {
    let id = |k: u64| Id::new(Scope([0xaa; 16]), k).unwrap();
    let node =
        |n: u64, kind: &str, parent: Option<(u64, Option<u64>)>| replica::world_model::Node {
            id: id(n),
            kind: kind.to_owned(),
            parent: parent.map(|p| id(p.0)),
            slot: parent.and_then(|p| p.1),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
    let draft = replica::world_model::Draft {
        kinds: kinds.clone(),
        souls: Default::default(),
        audiences: Default::default(),
        nodes: vec![
            node(1, root, None),
            node(2, parent, Some((1, None))),
            node(3, child, Some((2, Some(slot)))),
        ],
        links: Vec::new(),
    };
    replica::tree::Tree::load(&draft)
        .err()
        .map(|r| r.name.to_owned())
}

/// #7715: a pin neither this build makes nor the fork's kinds text keeps is still refused by name.
#[test]
fn a_fork_pinning_a_revision_nothing_keeps_is_refused_by_name() {
    let (d, header, [thing, ground]) = forked_on_another_build("fork-unknown");
    let unknown = pin(plain(&thing.1), 7);
    // The ground as this build makes it: the unknown pin is the only one missing.
    let header = kinds_of(&header, |k| {
        for p in k.iter_mut() {
            if *p == thing.1 {
                p.clone_from(&unknown);
            } else if *p == ground.1 {
                p.clone_from(&ground.0);
            }
        }
    });
    std::fs::write(d.join("boot"), public_boot(&d, &header).unwrap()).unwrap();
    for kept in [true, false] {
        if !kept {
            std::fs::remove_file(d.join(KEPT_KINDS)).unwrap();
        }
        let e = fork_kinds(&d, &header, &mut built()).expect_err("an unknown pin");
        println!("{e}");
        assert!(
            e.starts_with(&format!(
                "served-fork-support-mismatch: the world's header pins {unknown}, which this build does not make"
            )),
            "{e}"
        );
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// #7715 on a real world: a folder an earlier build seeded and served (its `header`, `facts.json`, `entries/` and
/// `world.kinds` as that build wrote them, `SOULS_KEPT_WORLD`), read by this build: every pin of its header is made
/// by this build or kept by its kinds text. Prints the pins this build makes otherwise and takes as kept.
#[test]
#[ignore = "needs a world folder an earlier build seeded and served (SOULS_KEPT_WORLD)"]
fn a_world_folders_pins_are_made_or_kept_by_this_build() {
    let dir = PathBuf::from(std::env::var("SOULS_KEPT_WORLD").expect("SOULS_KEPT_WORLD"));
    let header = Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    let facts = std::fs::read_to_string(dir.join("facts.json")).unwrap();
    let mut found = Vec::new();
    entries(&dir.join("entries"), &mut found).unwrap();
    let mut b = build(&facts, &found).unwrap();
    let kept = std::fs::read_to_string(dir.join(KEPT_KINDS)).unwrap();
    let taken = kept_revisions(&kept, &header, &mut b);
    let shown: Vec<&str> = taken.iter().map(Name::as_str).collect();
    println!(
        "{} pins this build makes otherwise, kept: {shown:?}",
        taken.len()
    );
    let unmade: Vec<&str> = header
        .kinds
        .iter()
        .filter(|k| !b.header.kinds.contains(k) && !taken.contains(k))
        .map(Name::as_str)
        .collect();
    assert!(unmade.is_empty(), "neither made nor kept: {unmade:?}");
}

/// #6802 (A4): a fork's start takes an entry its `boot` does not name only as an added kind's: one of a kind its
/// header pins by no revision. Anything else of its support changed is refused `served-fork-support-mismatch`,
/// each shown: a pinned entry's file changed or gone, `boot` or the header changed, a pin this build does not
/// make, an extra file whose kind the header pins already, and one that is no entry.
#[test]
fn a_fork_takes_an_added_kinds_entry_and_refuses_any_other_change_to_its_support() {
    let header = built().header;
    let d = folder("fork-support");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::write(d.join("facts.json"), b"{}").unwrap();
    let hall = entries.join("eden.hall.json");
    let pinned = r#"{"format": "souls-entry/1", "kind": "eden:hall"}"#;
    std::fs::write(&hall, pinned).unwrap();
    // As the fork copies it from the template: written once.
    std::fs::write(d.join("boot"), public_boot(&d, &header).unwrap()).unwrap();
    let boot = std::fs::read(d.join("boot")).unwrap();
    let refused = |h: &Header, built: &[Name], what: &str| {
        let e = fork_support(&d, h, built).expect_err(what);
        println!("{what}: {e}");
        assert!(
            e.starts_with("served-fork-support-mismatch: "),
            "{what}: {e}"
        );
    };
    fork_support(&d, &header, &header.kinds).expect("as forked");
    // The release's move adds an entry of a kind the header pins by no revision: taken, and so is a build that
    // makes it beside the header's kinds.
    std::fs::write(
        entries.join("trial.sign.json"),
        r#"{"format": "souls-entry/1", "kind": "trial:sign"}"#,
    )
    .unwrap();
    let mut more = header.kinds.clone();
    more.push(Name::new(&pin("trial:sign", 9)).unwrap());
    fork_support(&d, &header, &more).expect("an added kind's entry");
    std::fs::write(
        &hall,
        r#"{"format": "souls-entry/1", "kind": "eden:hall", "owner": "place"}"#,
    )
    .unwrap();
    refused(&header, &more, "a pinned entry's file changed");
    std::fs::remove_file(&hall).unwrap();
    refused(&header, &more, "a pinned entry's file removed");
    std::fs::write(&hall, pinned).unwrap();
    let other = kinds_of(&header, |k| {
        k.pop();
    });
    std::fs::write(
        d.join("boot"),
        boot_of(&d, &other.kinds, &worldd::boot::boot_files(&boot).unwrap()).unwrap(),
    )
    .unwrap();
    refused(&header, &more, "boot changed");
    std::fs::write(d.join("boot"), &boot).unwrap();
    refused(&other, &more, "the header changed");
    refused(
        &header,
        &header.kinds[1..],
        "a pin of the header this build does not make",
    );
    let again = entries.join("again.json");
    std::fs::write(
        &again,
        format!(
            r#"{{"format": "souls-entry/1", "kind": "{}"}}"#,
            plain(header.kinds[0].as_str())
        ),
    )
    .unwrap();
    refused(
        &header,
        &more,
        "an extra file whose kind the header pins already",
    );
    std::fs::write(&again, "{}").unwrap();
    refused(&header, &more, "an extra file that is no entry");
    std::fs::remove_file(&again).unwrap();
    fork_support(&d, &header, &more).expect("as it was");
    let _ = std::fs::remove_dir_all(&d);
}

/// #6802 (A5): a creator's definition of the same plain name as a kind the release added is the world's: the
/// added kind is not defined beside it (the start says `kinds.added-clash`) and stays unmade here; another added
/// kind is defined.
/// #11113: the release's known kinds are in a world's rules and its kinds text, and not among the world's own; one
/// whose name the world has is the world's, and a pin an earlier list gave keeps its rules.
#[test]
fn a_known_kind_has_rules_and_is_none_of_the_worlds_until_defined() {
    let mut b = built();
    let list = import_eden::known::known().unwrap();
    let (mine, other) = (list[0].pin.clone(), list[1].pin.clone());
    let theirs = pin(plain(&mine), 5);
    let thing = b.rules.kinds.values().find(|k| k.owner == "thing").cloned();
    b.rules.kinds.insert(theirs.clone(), thing.unwrap());
    let header = b.header.clone();
    let tree = Replica::start(b.header.stored()).unwrap();
    known_kinds(&mut b, tree.tree()).unwrap();
    assert!(!b.rules.kinds.contains_key(&mine), "the world has {theirs}");
    assert_eq!(b.rules.kinds[&other].slots.len() as u64, list[1].slots);
    assert!(b.header == header, "none is pinned");
    let read = replica::world_model::known_kinds(&b.kinds_text).unwrap();
    assert!(read.contains_key(&other) && !read.contains_key(&mine));
    assert!(!parse_kinds(&b.kinds_text).unwrap().contains_key(&other));
    let was = pin(plain(&other), 5);
    let mut kinds = BTreeMap::new();
    replica::world_model::take_known([was.as_str()].into_iter(), &read, &mut kinds);
    assert_eq!(kinds.get(&was), Some(&read[&other]));
}

#[test]
fn a_creators_kind_of_an_added_kinds_name_is_kept_and_the_added_one_is_not_defined() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Part, Rest};
    use replica::pose::{Pose, Quat, Support};
    let mut b = built();
    let world = b.header.clone();
    let place = b
        .rules
        .kinds
        .values()
        .find(|k| k.owner == "place")
        .unwrap()
        .clone();
    let (sign, wave) = (pin("trial:sign", 5), pin("trial:wave", 6));
    for p in [&sign, &wave] {
        b.rules.kinds.insert(p.clone(), place.clone());
    }
    b.header = kinds_of(&b.header, |k| k.extend([sign.clone(), wave.clone()]));
    adopt(&mut b, world.clone(), &BTreeMap::new());
    assert_eq!(b.anew, vec![sign.clone(), wave.clone()], "both added");
    // The creator's own `trial:sign`, as an edit commits it (`replica::edit`): a `souls:kind` node at the root.
    let creators = replica::kinds::defined::read(
        br#"{"format":"souls-entry/1","kind":"trial:sign","owner":"thing",
               "geometry":{"bounds_mm":[1000,1200,1000]},"text":{"name":"sign"}}"#,
        &|_| false,
    )
    .expect("a creator's record");
    let mut copy = Replica::start(world.stored()).unwrap();
    let root = world.zone;
    let create = Change::Create {
        node: Id::new(Scope([0x6c; 16]), 1).unwrap(),
        kind: Name::new(&replica::kinds::defined::kind().0).unwrap(),
        pose: Pose {
            frame: Frame {
                node: root,
                slot: None,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([
            (
                replica::kinds::defined::NAME,
                Value::Text(Name::new(&creators.full).unwrap()),
            ),
            (
                replica::kinds::defined::ENTRY,
                Value::Bytes(creators.bytes.clone()),
            ),
        ]),
    };
    let effect = Effect {
        envelope: Envelope {
            sequence: copy.tree().next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: root,
        },
        body: Body::Changes(vec![ChangeRec {
            change: create,
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = Part::read(
        &encode(&Value::Map(
            [
                (1, Value::Bytes(world.hash().to_bytes())),
                (2, Value::Array(vec![effect.to_value()])),
            ]
            .into(),
        ))
        .unwrap(),
    )
    .unwrap();
    copy.apply(&part).expect("the creator's definition");
    let entry = |k: &str| {
        (
            k.to_owned(),
            json::parse(&format!("{{\"kind\": \"{k}\"}}")).unwrap(),
        )
    };
    let define = added_kinds(
        &mut b,
        copy.tree(),
        &[entry("trial:sign"), entry("trial:wave")],
    );
    let names: Vec<&str> = define.iter().map(Name::as_str).collect();
    assert_eq!(names, [wave.as_str()], "the other added kind alone");
    assert_eq!(b.anew, vec![sign], "the release's trial:sign stays unmade");
    assert!(
        replica::kinds::defined::defines(copy.tree(), &Name::new(&creators.full).unwrap()),
        "the creator's is kept"
    );
}
