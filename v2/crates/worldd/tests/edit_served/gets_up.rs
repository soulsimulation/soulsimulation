//! #12167: somebody sits or lies on the ground, by their own act, in the only gap of a wall, and another is sent through it.
//! Whoever is down gets up as they make way, and the walker gets through.

use super::*;

/// The middle of the pen, on open ground.
fn mid() -> Vec3 {
    v3(-54 * M, 0, 40 * M)
}

/// The point `(x, z)` mm from [`mid`].
fn off(x: i64, z: i64) -> Vec3 {
    v3(mid().x + x * 1000, 0, mid().z + z * 1000)
}

/// The test world with two Souls and a pen of 5 m about [`mid`], its one gap 0.84 m wide in the middle of its east wall.
fn pen(tag: &str) -> (Seeded, PathBuf) {
    const WALLS: &str = "[[-2500, 0, 50, 2550, 0, 0, 2400, 0, 0], [0, -2500, 2550, 50, 0, 0, 2400, 0, 0], \
        [0, 2500, 2550, 50, 0, 0, 2400, 0, 0], [2500, 1485, 50, 1065, 0, 0, 2400, 0, 0], \
        [2500, -1485, 50, 1065, 0, 0, 2400, 0, 0]]";
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let kind = format!(
        r#"{{"ref": "core-wall@1", "hash": "{}", "name": "core:wall", "form": "point", "layer": "solid", "door": false, "mesh": false, "slots": 0}}"#,
        "cd".repeat(32)
    );
    let at = format!("[{}, 0, {}, 0]", mid().x / 1000, mid().z / 1000);
    let wall = format!(
        r#"{{"id": "wall", "def": "core-wall@1", "ref": "core-wall@1", "parent": null, "pose": {at}, "world": {at}, "scale_ppm": 1000000, "name": "wall", "solids": {WALLS}}}"#
    );
    for (k, v) in top.iter_mut() {
        if let json::Value::Arr(rows) = v {
            match k.as_str() {
                "kinds" => rows.push(json::parse(&kind).unwrap()),
                "things" => rows.push(json::parse(&wall).unwrap()),
                _ => {}
            }
        }
    }
    let d = scratch(tag);
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let body =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/body/humanoid.json");
    std::fs::copy(body, entries.join("humanoid.json")).unwrap();
    let w = seed_entries(&d, &f.to_json(), 2, (-50, 40), Some(&entries));
    (w, d.join("s"))
}

/// Whether a field of `body` says `word`, in whatever space.
fn says(w: &Seeded, body: Id, word: &str) -> bool {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let node = t.node(t.handle(body).unwrap()).unwrap();
    let mut words = node.fields().values().filter_map(|v| match v {
        Value::Text(n) => n.as_str().rsplit(':').next().map(str::to_owned),
        _ => None,
    });
    words.any(|w| w == word)
}

fn gets_up(tag: &str, verb: &str, down: &str) {
    let (w, socket) = pen(tag);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let walk = |h: &mut Hand, to: Vec3| {
        h.walk_to(w.ground, to);
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "{tag}: walks to {to:?}: {got:?}");
    };
    walk(&mut hands[1], off(6_000, 1_500));
    walk(&mut hands[0], off(4_000, 0));
    walk(&mut hands[0], off(2_500, 0));
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    let got = hands[0].act(verb, bodies[0], BTreeMap::new());
    assert_eq!(got.kind, 1, "{tag}: {got:?}");
    let was = body_at(&w, bodies[0]);
    assert!(says(&w, bodies[0], down), "{tag}: they are down");
    walk(&mut hands[1], mid());
    let moved = sim::spots::flat(body_at(&w, bodies[0]), was);
    println!("#12167 {tag}: moved {moved} um for the walker");
    assert!(moved > 500_000, "{tag}: they make way, {moved} um");
    assert!(says(&w, bodies[0], "stand"), "{tag}: they are up");
    assert!(!says(&w, bodies[0], down), "{tag}: they are down no more");
}

#[test]
fn i12167_who_sits_in_the_only_way_gets_up_to_make_way() {
    gets_up("12167-sits", "eden:sit_down", "sit");
}

#[test]
fn i12167_who_lies_in_the_only_way_gets_up_to_make_way() {
    gets_up("12167-lies", "eden:lie_down", "lie");
}
