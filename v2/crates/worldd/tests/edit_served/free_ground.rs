//! #11864 in a served world, with the shipped body: two sit down on the lawn where they stand, and who lies down beside
//! them then lies clear of both. Three who walked to one fire and warmed themselves there watch the stars beside it, and
//! nobody lies in the fire or through another.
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

/// Three are sent to one burning fire, warm themselves there and watch the stars from where they then stand, each asked
/// a moment after the other.
#[test]
fn i11864_three_who_warmed_at_one_fire_watch_the_stars_beside_it() {
    /// Where the fire is, µm, and how far out its ring of stones goes, as its entry says.
    const FIRE: [i64; 2] = [-36 * M, 30 * M];
    const STONES: i64 = 900_000;
    const RADIUS: i64 = 280_000;
    let d = scratch("firestars");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in ["body/humanoid.json", "camp/campfire.json"] {
        let name = file.rsplit('/').next().unwrap();
        std::fs::copy(kinds.join(file), entries.join(name)).unwrap();
    }
    let w = seed_entries(&d, &with_fire(FIRE), 3, (-40, 30), Some(&entries));
    let socket = d.join("s");
    let s = serve_clocked(&w, &socket);
    s.line("listening ", 120);
    #[expect(clippy::let_and_return, reason = "what it reads from is dropped here")]
    let fire = {
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let on = t.children(t.handle(w.ground).unwrap()).unwrap();
        let fires = on
            .iter()
            .map(|h| t.node(*h).unwrap())
            .filter(|n| import_eden::entry_name(n.kind().as_str(), n.fields()) == "eden:campfire");
        let id = fires.map(|n| n.id()).next().expect("the fire stands");
        id
    };
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    // Each is asked before anybody's answer is read, so all three are at it at once.
    let mut all = |verb: &str, on: &dyn Fn(usize) -> Id, p: BTreeMap<u64, Value>| {
        for (k, hand) in hands.iter_mut().enumerate() {
            hand.send(verb, on(k), p.clone());
        }
        for (k, hand) in hands.iter_mut().enumerate() {
            let got = socket_end(&mut hand.s);
            println!("#11864 | {verb} | Soul {k}: {} {}", got.kind, got.reason);
            assert_eq!(got.kind, 1, "{verb}, Soul {k}: {got:?}");
        }
    };
    all("eden:walk", &|_| fire, BTreeMap::new());
    // Each has its body from its first intent on.
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    all("eden:warm", &|_| fire, BTreeMap::new());
    for b in &bodies {
        println!("#11864 | warmed | at {:?}", body_at(&w, *b));
    }
    // A minute of it: they get up where they lay.
    let seconds = vec![Value::Bytes(b"for".to_vec()), Value::Uint(60)];
    let minute = BTreeMap::from([(1, Value::Array(vec![Value::Array(seconds)]))]);
    all("eden:stargaze", &|k| bodies[k], minute);
    let lines: Vec<Vec<Vec3>> = bodies
        .iter()
        .map(|b| lies_along(&pose_now(&w, *b)))
        .collect();
    for (k, line) in lines.iter().enumerate() {
        println!(
            "#11864 | stars | Soul {k} from {:?} to {:?}",
            line[0], line[12]
        );
        let off = |p: &Vec3| sim::spots::flat(*p, v3(FIRE[0], 0, FIRE[1]));
        let least = line.iter().map(off).min().unwrap();
        assert!(
            least >= STONES + RADIUS - 10_000,
            "Soul {k} lies {least} µm from the fire's middle"
        );
        for (n, other) in lines.iter().enumerate().skip(k + 1) {
            let gaps = line
                .iter()
                .flat_map(|p| other.iter().map(|q| sim::spots::flat(*p, *q)));
            let least = gaps.min().unwrap();
            assert!(
                least >= 2 * RADIUS - 10_000,
                "Souls {k} and {n}: {least} µm"
            );
        }
    }
}

/// The test world with a campfire of Eden's at `at` (µm), burning: its logs and the three to sit on are solid.
fn with_fire(at: [i64; 2]) -> String {
    const SOLIDS: &str = "[[0, 300, 60, 219, 180023, 23, 272, 0, 0], [0, -100, 60, 219, 180023, 158, 407, 0, 0], [259, -151, 60, 219, 300298, 23, 272, 0, 0], [-87, 51, 60, 219, 300298, 158, 407, 0, 0], [-261, -147, 60, 219, 60619, 23, 272, 0, 0], [87, 49, 60, 219, 60619, 158, 407, 0, 0], [1683, 1081, 700, 200, 57296, 0, 200, 0, 0], [1683, 1081, 700, 200, 57296, 200, 400, 0, 0], [83, -1998, 700, 200, 177617, 0, 200, 0, 0], [83, -1998, 700, 200, 177617, 200, 400, 0, 0], [-1767, 937, 700, 200, 297938, 0, 200, 0, 0], [-1767, 937, 700, 200, 297938, 200, 400, 0, 0]]";
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let [x, z] = at.map(|v| v / 1000);
    let kind = format!(
        r#"{{"ref": "core-campfire@1", "hash": "{}", "name": "core:campfire", "form": "point"}}"#,
        "cf".repeat(32)
    );
    let fire = format!(
        r#"{{"id": "e_fire", "def": "core-campfire@1", "ref": "core-campfire@1", "parent": null,
          "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "fire",
          "entry": "eden:campfire", "state": {{"lit": true}}, "solids": {SOLIDS}}}"#
    );
    for (k, v) in top.iter_mut() {
        if let json::Value::Arr(rows) = v {
            match k.as_str() {
                "kinds" => rows.push(json::parse(&kind).unwrap()),
                "things" => rows.push(json::parse(&fire).unwrap()),
                _ => {}
            }
        }
    }
    f.to_json()
}

/// Thirteen points along the line a body lies on, from its feet's end to its head's, each at least its radius within it.
fn lies_along(p: &replica::pose::Pose) -> Vec<Vec3> {
    let ahead = p.orientation.rotate(v3(M, 0, 0)).unwrap();
    let by = |n: i64| n * 595_000 / 6 / 1000;
    let at = |by: i64| {
        v3(
            p.position.x + ahead.x * by / 1000,
            0,
            p.position.z + ahead.z * by / 1000,
        )
    };
    (-6..=6).map(|n| at(by(n))).collect()
}
