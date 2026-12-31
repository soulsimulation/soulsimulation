use super::*;
use crate::ground::Patch;
use crate::ground::scene::Xform;
use crate::links::{Kind, Link};
use replica::ids::Scope;

#[test]
fn class_preparation_noops_and_standard_copy_do_not_run_a_clock_checker() {
    let make_town = || {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let root = imported.nodes["world"];
        let ground = imported.nodes["ground"];
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        Town::new(
            imported.tree,
            ground,
            Doors::new(header, imported.rules, next),
        )
        .unwrap()
    };
    let mut standard = make_town();
    std::thread::spawn(move || {
        crate::commit::mark_clock_thread();
        standard.prepare_classes([]).unwrap();
        standard.prepare_classes([Size::Standard]).unwrap();
        let copy = standard.copy().unwrap();
        assert_eq!(copy.ground, standard.ground);
        assert_eq!(
            copy.surfaces.keys().collect::<Vec<_>>(),
            standard.surfaces.keys().collect::<Vec<_>>()
        );
        assert!(copy.classes.is_empty());
    })
    .join()
    .unwrap();

    let mut prepared = make_town();
    prepared.prepare_classes([Size::Large]).unwrap();
    std::thread::spawn(move || {
        let identity = |town: &Town| {
            let geometry = &town.classes[&Size::Large];
            (
                Arc::as_ptr(&geometry.basis.layout),
                Arc::as_ptr(&geometry.basis.open),
                geometry
                    .surfaces
                    .iter()
                    .map(|(&id, surface)| (id, surface as *const Surface))
                    .collect::<Vec<_>>(),
            )
        };
        let before = identity(&prepared);
        crate::commit::mark_clock_thread();
        prepared
            .prepare_classes([Size::Standard, Size::Large, Size::Large])
            .unwrap();
        assert_eq!(identity(&prepared), before);
        assert_eq!(prepared.classes.len(), 1);
        #[cfg(debug_assertions)]
        {
            let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                prepared.prepare_classes([Size::Giant])
            }))
            .expect_err("a genuinely missing class remains guarded on the clock");
            let message = panic
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| panic.downcast_ref::<String>().map(String::as_str));
            assert_eq!(
                message,
                Some("a rule check or route search ran on the clock thread")
            );
            assert!(prepared.surfaces_for(Size::Giant).is_none());
            assert_eq!(identity(&prepared), before);
        }
    })
    .join()
    .unwrap();
}

#[test]
fn prepared_installations_keep_geometry_and_versions_independent() {
    let id = |n| Id::new(Scope([93; 16]), n).unwrap();
    let floor = id(1);
    let piece = Piece {
        outline: vec![vec![[0, 0, 0], [1000, 0, 0], [0, 0, 1000]]],
        vertices: vec![[0, 0, 0], [1000, 0, 0], [0, 0, 1000]],
        triangles: vec![[0, 1, 2]],
        ground: crate::gaits::Ground::Dry,
    };
    let building = Building {
        thing: id(2),
        links: vec![Link {
            id: id(3),
            kind: Kind::Step,
            nodes: [floor, id(4)],
            owner: id(2),
            width: 1_000_000,
            ends: [None, None],
            line: vec![Vec3::ZERO, Vec3::new(100_000, 0, 100_000)],
            door: None,
            blocked: None,
            holds: Vec::new(),
            kept: None,
        }],
        floors: BTreeMap::from([(
            floor,
            (
                0,
                Patch {
                    radius: HUMAN_RADIUS,
                    pieces: vec![piece.clone()],
                    meets: Vec::new(),
                },
            ),
        )]),
        place: Xform::IDENTITY,
        loose: Vec::new(),
        feet: Vec::new(),
        room: None,
        asked: Arc::default(),
    };
    let facts = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&facts.text).unwrap();
    let root = imported.nodes["world"];
    let ground = imported.nodes["ground"];
    let header = import_eden::header(root, &imported.rules).unwrap();
    let next = imported.tree.to_state().next;
    let town = Town::new(
        imported.tree,
        ground,
        Doors::new(header, imported.rules, next),
    )
    .unwrap();
    let prepared = Rebuilt {
        after: town.basis(),
        before_layout: Arc::clone(&town.basis.layout),
        prerequisites: Arc::new(Vec::new()),
        words: Arc::new(BTreeSet::new()),
        classes: BTreeMap::new(),
        touched: BTreeSet::from([floor]),
        versions: Versions::default(),
        fresh: Fresh::Buildings(vec![(
            building,
            BTreeMap::from([(floor, Surface::new(floor, vec![piece]))]),
        )]),
        why: None,
    };
    let (mut live, mut worker) = prepared.into_pair();
    live.versions.bump([&floor]);
    live.touched.clear();
    assert_eq!(worker.versions.of(floor), 0);
    assert!(worker.touched.contains(&floor));
    let Fresh::Buildings(live) = &mut live.fresh else {
        panic!("building install")
    };
    let Fresh::Buildings(worker) = &mut worker.fresh else {
        panic!("building install")
    };
    live[0].0.links[0].line.clear();
    live[0].1.get_mut(&floor).unwrap().replace(&[0], Vec::new());
    let frame = Frame {
        node: floor,
        slot: None,
    };
    let at = Vec3::new(100_000, 0, 100_000);
    assert!(
        live[0].1[&floor]
            .place(id(5), frame, at, Quat::IDENTITY)
            .is_err()
    );
    assert!(
        worker[0].1[&floor]
            .place(id(5), frame, at, Quat::IDENTITY)
            .is_ok()
    );
    assert_eq!(worker[0].0.links[0].line.len(), 2);
    worker[0].0.floors.clear();
    assert_eq!(
        live[0].0.floors[&floor].1.pieces[0].triangles,
        vec![[0, 1, 2]]
    );
}
