//! #11864 in a served world, with the shipped body: two sit down on the lawn where they stand, and who lies down beside
//! them then lies clear of both. Three who walked to one fire and warmed themselves there watch the stars beside it, and
//! nobody lies in the fire or through another.
//! `cargo test -p worldd --test edit_served free_ground -- --nocapture`.

use super::*;

/// `body`'s last body row: its whole pose.
pub(super) fn pose_now(w: &Seeded, body: Id) -> replica::pose::Pose {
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

/// #12027: one is down on the lawn by the ordinary act `verb`; another is sent to them, comes to stand before them, facing
/// them, and lies down there: neither of the two is in the other. Asked where they stand, they would lie with their feet
/// in the first.
fn lies_down_before_one_who(tag: &str, verb: &str) {
    let (w, socket) = stand_beside::lawn_of(tag, 2);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let lawn = v3(-37 * M, 0, 30 * M);
    for (k, at) in [(0, lawn), (1, v3(lawn.x, 0, lawn.z + 3 * M))] {
        hands[k].walk_to(w.ground, at);
        let got = socket_end(&mut hands[k].s);
        assert_eq!(got.kind, 1, "{got:?}");
    }
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    let got = hands[0].act(verb, bodies[0], BTreeMap::new());
    assert_eq!(got.kind, 1, "{verb}: {got:?}");
    let first = pose_now(&w, bodies[0]);
    hands[1].walk_to(w.ground, first.position);
    let got = socket_end(&mut hands[1].s);
    assert_eq!(got.kind, 1, "{got:?}");
    let stood = pose_now(&w, bodies[1]);
    let line = match verb {
        "eden:lie_down" => lies_along(&first),
        _ => vec![first.position],
    };
    let gap = |p: &replica::pose::Pose| {
        let gaps = (lies_along(p).into_iter())
            .flat_map(|q| line.iter().map(move |o| sim::spots::flat(q, *o)));
        gaps.min().unwrap()
    };
    assert!(gap(&stood) < 400_000, "the row asks nothing: {stood:?}");
    let got = hands[1].act("eden:lie_down", bodies[1], BTreeMap::new());
    assert_eq!(got.kind, 1, "lies: {got:?}");
    // The act is over with the word to turn; the body has turned a tick later.
    pass(&w, Duration::from_secs(1));
    let lies = pose_now(&w, bodies[1]);
    println!(
        "#12027 | {verb} at {first:?}; the other stood at {stood:?}, {} µm if it lay there; lies at {lies:?}, {} µm off",
        gap(&stood),
        gap(&lies)
    );
    assert!(gap(&lies) >= 550_000, "{} µm from the first", gap(&lies));
}

#[test]
fn i12027_who_lies_down_before_one_who_lies_is_clear_of_them() {
    lies_down_before_one_who("lielie", "eden:lie_down");
}

#[test]
fn i12027_who_lies_down_before_one_who_sits_is_clear_of_them() {
    lies_down_before_one_who("liesit", "eden:sit_down");
}

/// #12027: one lies on the lawn and one sits off their end. A third comes to stand nearer to them than two stand, or in
/// the corner between them, and lies down there: the world sets it apart first, or it goes a few steps to find room, and
/// where it lies once all that is over its line is clear of theirs.
#[test]
fn i12027_who_goes_a_step_aside_first_lies_clear_too() {
    let (w, socket) = stand_beside::lawn_of("asidelie", 3);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let to = |hand: &mut Hand, at: Vec3| {
        hand.walk_to(w.ground, at);
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "{got:?}");
    };
    let lawn = v3(-37 * M, 0, 30 * M);
    to(&mut hands[0], lawn);
    to(&mut hands[1], v3(lawn.x + 1_300_000, 0, lawn.z + 650_000));
    to(&mut hands[2], v3(lawn.x, 0, lawn.z + 4 * M));
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    for (k, verb) in [(0, "eden:lie_down"), (1, "eden:sit_down")] {
        let got = hands[k].act(verb, bodies[k], BTreeMap::new());
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
    }
    pass(&w, Duration::from_secs(1));
    let mut theirs = lies_along(&pose_now(&w, bodies[0]));
    theirs.push(pose_now(&w, bodies[1]).position);
    let gap = |p: &replica::pose::Pose| {
        let gaps = (lies_along(p).into_iter())
            .flat_map(|q| theirs.iter().map(move |o| sim::spots::flat(q, *o)));
        gaps.min().unwrap()
    };
    let mut went = Vec::new();
    for (x, z) in [(0, 590), (-300, 590), (300, -590), (-600, -590), (650, 650)] {
        let at = v3(lawn.x + x * 1000, 0, lawn.z + z * 1000);
        to(&mut hands[2], v3(lawn.x + x * 3000, 0, lawn.z + z * 6000));
        to(&mut hands[2], at);
        let stood = pose_now(&w, bodies[2]);
        let got = hands[2].act("eden:lie_down", bodies[2], BTreeMap::new());
        assert_eq!(got.kind, 1, "lies: {got:?}");
        pass(&w, Duration::from_secs(1));
        let lies = pose_now(&w, bodies[2]);
        let aside = sim::spots::flat(stood.position, lies.position);
        println!(
            "#12027 | aside | sent {x},{z}: stood {:?} faced {:?}, {} off if it lay so; went {aside}, lies {:?} faces {:?}, {} off",
            stood.position,
            stood.orientation.rotate(v3(1000, 0, 0)).unwrap(),
            gap(&stood),
            lies.position,
            lies.orientation.rotate(v3(1000, 0, 0)).unwrap(),
            gap(&lies)
        );
        went.push((aside, gap(&lies)));
    }
    assert!(
        went.iter().any(|(aside, _)| *aside > 100_000),
        "nobody went aside, the row asks nothing: {went:?}"
    );
    assert!(
        went.iter().all(|(_, gap)| *gap >= 550_000),
        "how far each went, and how far it lies from the others, µm: {went:?}"
    );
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
