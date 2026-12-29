//! #11864 in a served world, with the shipped body: two sit down on the lawn where they stand, and who lies down beside
//! them then lies clear of both.
//! `cargo test -p worldd --test edit_served i11864 -- --nocapture`.

use super::*;

/// `body`'s last body row: its whole pose.
fn pose_now(w: &Seeded, body: Id) -> replica::pose::Pose {
    let mut at = None;
    for p in logged_all(w) {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if b == body {
                    at = Some(pose);
                }
            }
        }
    }
    at.expect("a body row")
}

#[test]
fn i11864_two_sit_on_the_lawn_and_a_third_lies_clear_of_them() {
    let d = scratch("freeground");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/body/humanoid.json");
    std::fs::copy(root, entries.join("humanoid.json")).unwrap();
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        3,
        (-40, 30),
        Some(&entries),
    );
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    // The two who sit 0.9 m to either side of the one who lies down between them last.
    let places = [
        v3(-37 * M, 0, 30 * M - 900_000),
        v3(-37 * M, 0, 30 * M + 900_000),
        v3(-37 * M, 0, 30 * M),
    ];
    for (hand, at) in hands.iter_mut().zip(places) {
        hand.walk_to(w.ground, at);
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "{got:?}");
    }
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    for k in [0, 1] {
        let before = body_at(&w, bodies[k]);
        let got = hands[k].act("eden:sit_down", bodies[k], BTreeMap::new());
        assert_eq!(got.kind, 1, "sits: {got:?}");
        let after = body_at(&w, bodies[k]);
        assert!(
            sim::spots::flat(before, after) < 20_000,
            "it sits where it stood: {before:?} {after:?}"
        );
    }
    let got = hands[2].act("eden:lie_down", bodies[2], BTreeMap::new());
    assert_eq!(got.kind, 1, "lies: {got:?}");
    let p = pose_now(&w, bodies[2]);
    let ahead = p.orientation.rotate(v3(M, 0, 0)).unwrap();
    for (k, by) in (-6..=6)
        .map(|n| n * 595_000 / 6 / 1000)
        .flat_map(|by| [(0, by), (1, by)])
    {
        let q = v3(
            p.position.x + ahead.x * by / 1000,
            0,
            p.position.z + ahead.z * by / 1000,
        );
        let gap = sim::spots::flat(q, body_at(&w, bodies[k]));
        assert!(gap >= 550_000, "{gap} µm from the one who sits: {p:?}");
    }
    println!("#11864 | served | two sit where they stood, the third lies at {p:?} |");
}
