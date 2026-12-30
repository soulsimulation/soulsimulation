//! #11932 in a served world, with the shipped kinds: two who get up from a table and dance do so on free ground beside
//! it, and a touch that reaches no such ground is refused with the table's name, before anybody moves.
//! `cargo test -p worldd --test edit_served i11932 -- --nocapture`.

use super::member_bay::place;
use super::*;
use replica::world_model::show;

/// Where the table stands (m), and half of what it and its two chairs take up, with a body's radius (µm).
const TABLE: (i64, i64) = (-37, 30);
const TAKEN: [i64; 2] = [350_000 + 280_000, 800_000 + 280_000];

#[test]
fn i11932_two_across_a_table_dance_beside_it() {
    let d = scratch("across-a-table");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for f in [
        "body/humanoid",
        "games/chess_table",
        "together/dance_together",
        "together/handshake",
    ] {
        let name = f.split_once('/').unwrap().1;
        std::fs::copy(
            kinds.join(format!("{f}.json")),
            entries.join(format!("{name}.json")),
        )
        .unwrap();
    }
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        2,
        (TABLE.0 - 4, TABLE.1),
        Some(&entries),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let middle = v3(TABLE.0 * M, 0, TABLE.1 * M);
    let table = on_ground(&w, &rules, "eden:chess_table", (middle.x, middle.z));
    let table = place(&w, &socket, author, &[table])[&1];

    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let sides = [-800_000, 800_000].map(|x| v3(middle.x + x, 0, middle.z));
    let stand = |hands: &mut [Hand], at: [Vec3; 2]| {
        for (h, p) in hands.iter_mut().zip(at) {
            h.walk_to(w.ground, p);
            let got = socket_end(&mut h.s);
            assert_eq!(got.kind, 1, "a walk to {p:?}: {got:?}");
        }
    };
    stand(&mut hands, sides);
    let bodies = [body_of(&w, w.souls[0]), body_of(&w, w.souls[1])];
    let ask = |hands: &mut [Hand], kind: &str| {
        let got = hands[0].act(
            "activity:offer",
            w.ground,
            BTreeMap::from([
                (1, pinned_activity(&w, &format!("eden:{kind}_activity"))),
                (2, Value::Text(Name::new("eden:one").unwrap())),
                (3, Value::Array(vec![bodies[1].to_value()])),
            ]),
        );
        assert_eq!(got.kind, 1, "{kind} offered: {got:?}");
        let made = created_by(&w, &got.entries, &format!("eden:{kind}_activity@"));
        (made, hands[1].act("activity:accept", made, BTreeMap::new()))
    };
    let inside = |p: Vec3| {
        (p.x - middle.x).abs() < TAKEN[0] - 20_000 && (p.z - middle.z).abs() < TAKEN[1] - 20_000
    };

    // A handshake reaches no ground beside the table: refused, the table named, nobody moved.
    let before = bodies.map(|b| body_at(&w, b));
    let (offer, got) = ask(&mut hands, "handshake");
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "together.no-room"),
        "{got:?}"
    );
    assert!(got.detail.contains(&show(table)), "{}", got.detail);
    println!("i11932: a handshake across the table: {}", got.detail);
    let got = hands[0].act("activity:leave", offer, BTreeMap::new());
    assert_eq!(got.kind, 1, "taken back: {got:?}");
    pass(&w, Duration::from_secs(2));
    assert_eq!(bodies.map(|b| body_at(&w, b)), before, "nobody moved");

    // A dance does: both walk beside the table, and face each other there with nothing between.
    let (dance, got) = ask(&mut hands, "dance_together");
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&w, Duration::from_secs(12));
    let [a, b] = bodies.map(|b| body_at(&w, b));
    println!("i11932: they dance at {a:?} and {b:?}, the table at {middle:?}");
    for k in 0..=20 {
        let p = v3(a.x + (b.x - a.x) * k / 20, 0, a.z + (b.z - a.z) * k / 20);
        assert!(!inside(p), "the table is between them: {a:?}, {b:?}");
    }
    // Each has half a metre to spare on every side, less what a walk to a place ends short of it.
    for p in [a, b] {
        for (x, z) in [(450_000, 0), (-450_000, 0), (0, 450_000), (0, -450_000)] {
            assert!(!inside(v3(p.x + x, 0, p.z + z)), "against the table: {p:?}");
        }
    }
    let apart = sim::spots::flat(a, b);
    assert!((apart - 1_200_000).abs() <= 150_000, "{apart} µm apart");
    for (p, from) in [(a, before[0]), (b, before[1])] {
        assert!(sim::spots::flat(p, from) > 300_000, "both walked: {p:?}");
        assert!(
            sim::spots::flat(p, middle) < 2_500_000,
            "and not far: {p:?}"
        );
    }
    let got = hands[0].act("activity:leave", dance, BTreeMap::new());
    assert_eq!(got.kind, 1, "left: {got:?}");
    // #12053: it is over for the other as well, whose own leave is told that there is nothing to leave any more.
    let got = hands[1].act("activity:leave", dance, BTreeMap::new());
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "not-a-member"),
        "{got:?}"
    );
    for words in ["it is over", "There is nothing to let go"] {
        assert!(got.detail.contains(words), "{}", got.detail);
    }

    // On open ground the handshake is taken.
    stand(
        &mut hands,
        [-400_000, 400_000].map(|x| v3(middle.x + x, 0, middle.z + 4 * M)),
    );
    let (_, got) = ask(&mut hands, "handshake");
    assert_eq!(got.kind, 1, "on open ground: {got:?}");
}
