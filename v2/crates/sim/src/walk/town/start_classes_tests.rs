use super::*;

/// One class's geometry as plain values: every piece, the layout, the terrain flags, the open squares, the
/// buildings' order, what each building knows and reaches, the joined ones, and where each link is.
fn shape(g: &Geometry) -> [String; 7] {
    let b = &g.basis;
    [
        format!(
            "{:?}",
            g.surfaces
                .iter()
                .map(|(id, s)| (*id, format!("{:?}", s.pieces())))
                .collect::<Vec<_>>()
        ),
        format!("{} {:?}", b.layout.count, b.layout.squares),
        format!("{:?}", b.flags),
        format!(
            "{:?}",
            b.open
                .squares
                .iter()
                .map(|(k, p)| (*k, format!("{p:?}")))
                .collect::<Vec<_>>()
        ),
        format!(
            "{:?}",
            g.buildings.iter().map(|b| b.thing).collect::<Vec<_>>()
        ),
        format!("{:?} {:?} {:?}", b.known, b.reach, b.joined),
        format!("{:?}", g.link_at),
    ]
}

/// #7650: the digest of Eden's walk map as a start builds it (on the start's threads): its pieces, layout, flags,
/// open squares, buildings, joins and links, and each building's links (the steps between floors among them). Two
/// builds that print the same digest built the same walk map. Needs the exported Eden facts;
/// `cargo test -p sim --release --lib eden_walk_map_digest -- --ignored --nocapture`.
#[test]
#[ignore = "needs the exported Eden facts file"]
fn eden_walk_map_digest() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(path).expect("the Eden facts");
    let imported = import_eden::load(&text).unwrap();
    let ground = imported.nodes["ground"];
    let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
    let next = imported.tree.to_state().next;
    let doors = Doors::new(header, imported.rules, next);
    let (town, _) =
        Town::with_planner_on(imported.tree, ground, doors, crate::ground::START_THREADS).unwrap();
    let geometry = Geometry {
        map: town.map.clone(),
        surfaces: town.surfaces.clone(),
        buildings: town.buildings.clone(),
        basis: town.basis.clone(),
        link_at: town.link_at.clone(),
        passages: town.passages.clone(),
        square_pieces: town.square_pieces.clone(),
    };
    let mut all = shape(&geometry).join("\n");
    all.push_str(&format!(
        "{:?}",
        town.buildings.iter().map(|b| &b.links).collect::<Vec<_>>()
    ));
    let d = replica::ids::sha256(all.as_bytes());
    let hex: String = d.iter().map(|b| format!("{b:02x}")).collect();
    println!("walk map digest {hex} ({} bytes)", all.len());
}

/// [`shape`] of `size`'s geometry in `town`: a prepared class's, or the standard class's (the town's own fields).
fn shape_of(town: &Town, size: Size) -> [String; 7] {
    if size != Size::Standard {
        return shape(&town.classes[&size]);
    }
    shape(&Geometry {
        map: town.map.clone(),
        surfaces: town.surfaces.clone(),
        buildings: town.buildings.clone(),
        basis: town.basis.clone(),
        link_at: town.link_at.clone(),
        passages: town.passages.clone(),
        square_pieces: town.square_pieces.clone(),
    })
}

/// S12: a world's start cuts each class once on its threads, beside the standard cut, and copies it to the
/// planner; both towns hold the geometry the old path gave (one thread, then [`Town::prepare_classes`] on each).
#[test]
fn classes_cut_with_the_towns_equal_the_old_path() {
    const NAMES: [&str; 7] = [
        "pieces",
        "layout",
        "flags",
        "open squares",
        "buildings",
        "known reach joined",
        "link_at",
    ];
    let classes = [Size::Standard, Size::Large, Size::Giant];
    for seed in [1, 7] {
        let towns = |new: bool| {
            let facts = testworld::generate(seed, 0).unwrap();
            let imported = import_eden::load(&facts.text).unwrap();
            let root = imported.nodes["world"];
            let ground = imported.nodes["ground"];
            let header = import_eden::header(root, &imported.rules).unwrap();
            let next = imported.tree.to_state().next;
            let doors = Doors::new(header, imported.rules, next);
            if new {
                Town::with_planner_classes_on(
                    imported.tree,
                    ground,
                    doors,
                    crate::ground::START_THREADS,
                    classes,
                )
                .unwrap()
            } else {
                let (mut town, mut planner) =
                    Town::with_planner_on(imported.tree, ground, doors, 1).unwrap();
                town.prepare_classes(classes).unwrap();
                planner.prepare_classes(classes).unwrap();
                (town, planner)
            }
        };
        let (old, new) = (towns(false), towns(true));
        for (which, a, b) in [("town", &old.0, &new.0), ("planner", &old.1, &new.1)] {
            assert_eq!(
                a.classes.keys().collect::<Vec<_>>(),
                b.classes.keys().collect::<Vec<_>>(),
                "seed {seed} {which}: the classes"
            );
            for size in classes {
                let (x, y) = (shape_of(a, size), shape_of(b, size));
                assert!(x[4] != "[]", "seed {seed} has buildings");
                for (k, (x, y)) in x.iter().zip(&y).enumerate() {
                    assert!(
                        x == y,
                        "seed {seed} {which} {size:?}: the {} differ",
                        NAMES[k]
                    );
                }
            }
        }
    }
}
