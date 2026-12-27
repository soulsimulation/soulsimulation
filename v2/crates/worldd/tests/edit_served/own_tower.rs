//! #11540: a creator's own round tower, with a `building` section in its record. The front door is shut: a Soul opens it,
//! climbs the two winding flights to the room at the top, sits down in a chair there, and comes out again. While it is
//! up there the tower is not taken back from under it; when it has left, one undo takes the whole tower away. A world
//! stopped and started between keeps the storeys.
use super::creator_timed::{edit, on_ground};
use super::*;
use replica::kinds::defined;
use replica::world_model::plain;

#[path = "../god_kind_floors/tower.rs"]
mod tower;

/// The node of `kind` with field `field` as `value` under `thing`, at any depth.
fn part(w: &Seeded, thing: Id, kind: &str, field: Option<(u64, Value)>) -> Id {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let mut next = vec![t.handle(thing).expect("the tower")];
    while let Some(h) = next.pop() {
        for &c in t.children(h).unwrap_or(&[]) {
            let n = t.node(c).expect("a child");
            let of = plain(n.kind().as_str()) == kind;
            if of
                && field
                    .as_ref()
                    .is_none_or(|(f, v)| n.fields().get(f) == Some(v))
            {
                return n.id();
            }
            next.push(c);
        }
    }
    panic!("{kind} in the tower")
}

fn is_open(w: &Seeded, door: Id) -> bool {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let n = t.node(t.handle(door).expect("the door")).expect("the door");
    n.fields().get(&import_eden::F_OPEN) == Some(&Value::Uint(1))
}

#[test]
fn i11540_a_soul_climbs_a_creators_own_tower_sits_at_the_top_and_leaves() {
    let f = testworld::generate(1, 0).unwrap().text;
    let d = scratch("i11540");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for (from, to) in [
        ("doors/door.json", "door.json"),
        ("seating/chair.json", "chair.json"),
        ("body/humanoid.json", "humanoid.json"),
    ] {
        std::fs::copy(library.join(from), entries.join(to)).unwrap();
    }
    let w = seed_entries(&d, &f, 1, (-40, 40), Some(&entries));
    let author = creator(0xc7);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_with(&w, &socket, None);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pin = |k: &str| {
        let start = format!("{k}@");
        let mut names = rules.kinds.keys();
        names.find(|n| n.starts_with(&start)).expect(k).clone()
    };
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (0, 0);
    let mut put =
        |world: &mut UnixStream, ops| edit(&w, world, author.1, &mut sequence, &mut planned, ops);

    // Its door a tenth larger than the library's.
    let record = tower::own(&tower::library(), "mine:tower", false).to_json();
    let record = record.replacen(
        r#""opening":"front-door""#,
        r#""opening":"front-door","scale":1100"#,
        1,
    );
    assert!(record.contains("1100"));
    let kind = defined::read(record.as_bytes(), &|_| false).unwrap().full;
    let define = Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.into_bytes()))]),
    };
    let got = put(&mut world, vec![define]);
    assert_eq!(got.kind, 1, "defined: {got:?}");
    let place = on_ground(&w, 1, &kind, -40_000, 30_000, BTreeMap::new());
    let got = put(&mut world, vec![place]);
    assert_eq!(got.kind, 1, "placed: {got:?}");
    let thing = got.names[&1];
    let on = |level: u64| Some((import_eden::F_LEVEL, Value::Uint(level)));
    let top = part(&w, thing, "eden:floor", on(2));
    let room = part(&w, thing, "eden:room", on(2));
    let door = part(&w, thing, "eden:door", None);
    assert!(!is_open(&w, door), "the front door is shut");

    // A chair in the room at the top, as a creator furnishes any room.
    let chair = Op::Place {
        name: 1,
        kind: Name::new(&pin("eden:chair")).unwrap(),
        parent: Ref::Node(room),
        at: Spot {
            slot: None,
            position: v3(0, 0, -600_000),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let got = put(&mut world, vec![chair]);
    assert_eq!(got.kind, 1, "the chair at the top: {got:?}");
    let chair = got.names[&1];

    // The world is stopped and started: the tower is read from its log, and its kind from the world's own definition.
    drop(world);
    drop(server);
    let socket = d.join("s2");
    let server = serve_with(&w, &socket, None);
    server.line("listening ", 120);

    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-40_000_000, 0, 33_400_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "at the door: {got:?}");
    let got = hand.act("eden:open", door, BTreeMap::new());
    assert_eq!(got.kind, 1, "opened: {got:?}");
    assert!(is_open(&w, door));
    let height = |w: &Seeded| {
        let (copy, _) = served_copy(w);
        let t = copy.tree();
        let h = t.handle(w.souls[0]).unwrap();
        let g = t.handle(w.ground).unwrap();
        sim::ground::scene::xform_to(t, h, g).unwrap().pos.y
    };
    let climb = Instant::now();
    hand.walk_to(top, v3(0, 0, 500_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "up both flights: {got:?}");
    let up = height(&w);
    println!("at the top after {:?}, {up} µm up", climb.elapsed());
    assert!((6_000_000..=6_200_000).contains(&up), "{up}");
    let got = hand.act("eden:sit", chair, BTreeMap::new());
    assert_eq!(got.kind, 1, "sat down at the top: {got:?}");

    // Nobody loses the floor under them: the tower stays while somebody sits in it.
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (200, 0);
    let remove = vec![Op::Remove {
        node: Ref::Node(thing),
    }];
    let got = edit(
        &w,
        &mut world,
        author.1,
        &mut sequence,
        &mut planned,
        remove.clone(),
    );
    println!("the tower taken away with somebody in it: {got:?}");
    assert_eq!(got.kind, 2, "{got:?}");
    assert!(
        (6_000_000..=6_900_000).contains(&height(&w)),
        "still up there"
    );

    let got = hand.act("eden:rise", chair, BTreeMap::new());
    assert_eq!(got.kind, 1, "up from the chair: {got:?}");
    hand.walk_to(w.ground, v3(-40_000_000, 0, 36_000_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "down and out: {got:?}");
    assert!(height(&w).abs() < 300_000);
    let got = edit(
        &w,
        &mut world,
        author.1,
        &mut sequence,
        &mut planned,
        remove,
    );
    assert_eq!(got.kind, 1, "and nobody in it, it goes: {got:?}");
    let (copy, _) = served_copy(&w);
    for gone in [thing, top, room, door, chair] {
        assert!(copy.tree().handle(gone).is_none(), "{gone:?} went with it");
    }

    // Placed again and taken back by an undo: refused while somebody stands in it, whole when nobody does.
    let place = vec![on_ground(&w, 1, &kind, -40_000, 30_000, BTreeMap::new())];
    let got = edit(&w, &mut world, author.1, &mut sequence, &mut planned, place);
    assert_eq!(got.kind, 1, "placed again: {got:?}");
    let thing = got.names[&1];
    let first = part(&w, thing, "eden:floor", on(1));
    hand.walk_to(first, v3(0, 0, 0));
    let got = socket_end(&mut hand.s);
    assert_eq!(
        got.kind, 1,
        "through the shut door and one flight up: {got:?}"
    );
    let stands = |w: &Seeded| served_copy(w).0.tree().handle(thing).is_some();
    let got = member_bay::undo_from(&w, &socket, author, 300);
    println!("its undo with somebody in it: {got:?}");
    assert!(stands(&w), "it stays under them: {got:?}");
    assert!((3_000_000..=3_200_000).contains(&height(&w)));
    // Nor from under somebody on the stairs: asked for all the way up from the first storey to the top.
    let top = part(&w, thing, "eden:floor", on(2));
    hand.walk_to(top, v3(0, 0, 500_000));
    let mut world = connect_socket(&socket);
    for k in 0..12 {
        let remove = vec![Op::Remove {
            node: Ref::Node(thing),
        }];
        let mut at = (400 + 20 * k, 0);
        let got = edit(&w, &mut world, author.1, &mut at.0, &mut at.1, remove);
        println!(
            "{} µm up, asked to go: {} {}",
            height(&w),
            got.kind,
            got.reason
        );
        assert_eq!(got.kind, 2, "{got:?}");
        std::thread::sleep(Duration::from_millis(400));
    }
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "at the top: {got:?}");
    hand.walk_to(w.ground, v3(-40_000_000, 0, 36_000_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "out: {got:?}");
    let got = member_bay::undo_from(&w, &socket, author, 330);
    println!("its undo with nobody in it: {got:?}");
    assert_eq!(got.kind, 1, "{got:?}");
    assert!(!stands(&w), "all of it went");
}
