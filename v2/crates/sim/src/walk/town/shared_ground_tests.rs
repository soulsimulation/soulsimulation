use super::*;
use crate::ground::scene::F_SOLIDS;
use replica::effects::{Body as EffectBody, Change, ChangeRec, Effect, Envelope, Rest};
use replica::ids::Scope;
use replica::world_model::Audience;

fn id(n: u64) -> Id {
    Id::new(Scope([95; 16]), n).unwrap()
}

/// The nodes whose surface `a` and `b` hold as one cut, not two copies.
fn shared(a: &Town, b: &Town) -> BTreeSet<Id> {
    let one = |(n, s): (&Id, &Surface)| b.surfaces.get(n).is_some_and(|o| s.same_cut(o));
    a.surfaces
        .iter()
        .filter(|e| one(*e))
        .map(|(n, _)| *n)
        .collect()
}

/// M15 (#5514): the clock's, the planner's and the build check's towns hold one copy of the ground (each node's
/// surface, the route map's pieces, the terrain). An edit that cuts a building's floors again, installed in all
/// three as a world installs it, gives them its floors as cut again; the pieces it writes are copied for the town
/// that writes them, and nothing else stops being shared.
#[test]
fn the_three_towns_hold_one_ground_and_an_edit_copies_only_what_it_cuts() {
    let facts = testworld::generate(1, 200).unwrap();
    let imported = import_eden::load(&facts.text).unwrap();
    let root = imported.nodes["world"];
    let ground = imported.nodes["ground"];
    let header = import_eden::header(root, &imported.rules).unwrap();
    let next = imported.tree.to_state().next;
    let doors = Doors::new(header, imported.rules, next);
    let (mut town, mut planner) = Town::with_planner_on(imported.tree, ground, doors, 1).unwrap();
    let mut check = town.duplicate();
    let all: BTreeSet<Id> = town.surfaces.keys().copied().collect();
    assert!(all.len() > 1, "the test world has floors");
    for other in [&planner, &check] {
        assert_eq!(shared(&town, other), all, "every node's surface is one cut");
        assert_eq!(
            town.map.pieces_not_shared_with(&other.map),
            Vec::<Id>::new(),
            "the map's pieces are one copy"
        );
        let (t, o) = (&town.basis.open.terrain, &other.basis.open.terrain);
        assert_eq!(
            t.as_ref().map(Arc::as_ptr),
            o.as_ref().map(Arc::as_ptr),
            "one terrain"
        );
    }

    // A creator's edit: a thing with solids on a building's floor grows into a wall across it.
    let tree = &town.tree;
    let solid_on = |f: Id| {
        let mut stack: Vec<_> = tree.handle(f).into_iter().collect();
        while let Some(h) = stack.pop() {
            for &c in tree.children(h).unwrap_or(&[]) {
                let n = tree.node(c)?;
                if n.fields().contains_key(&F_SOLIDS) {
                    return Some(n.id());
                }
                stack.push(c);
            }
        }
        None
    };
    let node = town
        .buildings
        .iter()
        .filter(|b| b.thing != ground)
        .find_map(|b| b.floors.keys().find_map(|&f| solid_on(f)))
        .expect("a thing with solids on a floor");
    let wall = [0u64, 0, 4_000, 500, 0, 0, 1_500, 5, 0];
    let e = Effect {
        envelope: Envelope {
            sequence: town.doors.next,
            at: 0,
            cause: Cause::Intent(id(9_000)),
            actor: Actor::Creator(id(9_001)),
            audience: Audience::Everyone,
            node,
        },
        body: EffectBody::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field: F_SOLIDS,
                to: Value::Array(vec![Value::Array(
                    wall.iter().map(|&v| Value::Uint(v)).collect(),
                )]),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(town.doors.header.hash().to_bytes())),
        (2, Value::Array(vec![e.to_value()])),
    ])))
    .unwrap();
    let part = Part::read(&bytes).unwrap();
    let (base, header, versions, basis) = (
        town.tree.frozen(),
        town.doors.header.clone(),
        town.versions.clone(),
        town.basis(),
    );
    let r = Town::rebuild(base, &header, ground, &versions, &basis, &part).unwrap();
    assert!(!r.whole(), "only the building is cut again");
    let cut: BTreeSet<Id> = match &r.fresh {
        Fresh::Buildings(bs) => bs.iter().flat_map(|(_, f)| f.keys().copied()).collect(),
        _ => panic!("a building read again"),
    };
    let before: BTreeMap<Id, Surface> = town.surfaces.clone();
    let (live, worker) = r.into_pair();
    let third = live.copy();
    for (t, r) in [
        (&mut town, live),
        (&mut planner, worker),
        (&mut check, third),
    ] {
        t.install(r, &part)
            .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    }
    let all: BTreeSet<Id> = town.surfaces.keys().copied().collect();
    for other in [&planner, &check] {
        assert_eq!(
            shared(&town, other),
            all,
            "after the edit, still one cut of each node"
        );
    }
    for (n, s) in &town.surfaces {
        let kept = before.get(n).is_some_and(|b| b.same_cut(s));
        assert_eq!(
            !kept,
            cut.contains(n),
            "{}: only the floors cut again are new",
            show(*n)
        );
    }
    // The map's pieces each town holds apart: the re-cut floors' own (each map puts them on itself). A doorway the
    // edit wrote onto the open ground changes only that piece's portals, which are the map's own (M21, #5558),
    // never the shape it shares. Nothing on any other node.
    let apart = town.map.pieces_not_shared_with(&planner.map);
    assert_eq!(apart, town.map.pieces_not_shared_with(&check.map));
    let pieces = town.map.counts().0;
    let on_ground = apart.iter().filter(|&&n| n == ground).count();
    assert!(
        apart.iter().all(|n| *n == ground || cut.contains(n)),
        "only the re-cut floors' and the open ground's pieces are copied"
    );
    assert!(
        on_ground * 20 < pieces,
        "{on_ground} of the map's {pieces} pieces copied on the open ground"
    );
    println!(
        "M15: {} of {pieces} pieces held apart after the edit ({on_ground} on the open ground)",
        apart.len()
    );
}

/// M21 (#5558): routes found in the clock's town fill its caches (route lengths across a piece, a piece's
/// triangles' neighbours) and copy no piece the other towns share.
#[test]
fn routes_found_in_one_town_copy_no_shared_piece() {
    let facts = testworld::generate(1, 200).unwrap();
    let imported = import_eden::load(&facts.text).unwrap();
    let root = imported.nodes["world"];
    let ground = imported.nodes["ground"];
    let header = import_eden::header(root, &imported.rules).unwrap();
    let next = imported.tree.to_state().next;
    let doors = Doors::new(header, imported.rules, next);
    let (mut town, planner) = Town::with_planner_on(imported.tree, ground, doors, 1).unwrap();
    let check = town.duplicate();
    // A point inside each piece of the open ground: its first triangle's middle (µm).
    let (pieces, ..) = town.map.counts();
    let spots: Vec<Spot> = (0..pieces as u32)
        .filter(|&q| town.map.patch_of(q).node == ground)
        .filter_map(|q| {
            let pc = town.map.piece(q);
            let t = pc.triangles.first()?;
            let v = |k: usize| pc.vertices[t[k] as usize];
            let mid = |a: usize| (0..3).map(|k| i64::from(v(k)[a])).sum::<i64>() * 1000 / 3;
            town.map.spot(ground, Vec3::new(mid(0), mid(1), mid(2)))
        })
        .collect();
    assert!(spots.len() > 20, "the open ground has pieces");
    let mut found = 0;
    for k in 0..40 {
        let (a, b) = (
            spots[k * 7 % spots.len()],
            spots[(k * 13 + 5) % spots.len()],
        );
        found += usize::from(town.map.route(&town.tree, a, b, crate::routes::ALL).is_ok());
    }
    assert!(found > 20, "{found} of 40 routes found");
    for other in [&planner, &check] {
        assert_eq!(
            town.map.pieces_not_shared_with(&other.map),
            Vec::<Id>::new(),
            "the routes copied no shared piece"
        );
    }
}
