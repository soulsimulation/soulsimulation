//! #11932 in a served world, with the shipped kinds: two who get up from a table and dance do so on free ground beside
//! it, and a touch that reaches no such ground is refused with the table's name, before anybody moves.
//! `cargo test -p worldd --test edit_served across_a_table -- --nocapture`.

use super::member_bay::place;
use super::*;
use json::Value as J;
use replica::world_model::show;

/// Where the table stands (m), and half of what it and its two chairs take up, with a body's radius (µm).
const TABLE: (i64, i64) = (-37, 30);
const TAKEN: [i64; 2] = [350_000 + 280_000, 800_000 + 280_000];

/// The shipped kinds `files`, as the entries of a world in `d`.
fn shipped(d: &Path, files: &[&str]) -> PathBuf {
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for f in files {
        let name = f.split_once('/').unwrap().1;
        std::fs::copy(
            kinds.join(format!("{f}.json")),
            entries.join(format!("{name}.json")),
        )
        .unwrap();
    }
    entries
}

#[test]
fn i11932_two_across_a_table_dance_beside_it() {
    let d = scratch("across-a-table");
    let entries = shipped(
        &d,
        &[
            "body/humanoid",
            "games/chess_table",
            "together/dance_together",
            "together/handshake",
        ],
    );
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

/// Half of what a deck like the one on Eden's commons takes up (3 m by 2 m), and how high it is, mm.
const DECK: [i64; 2] = [1_500, 1_000];
const DECK_Y: i64 = 400;
/// How far the step along its one side comes out, mm.
const STEP: i64 = 700;

/// The test world with such a deck at `(x, z)` m, a step along its +z side.
fn with_deck((x, z): (i64, i64)) -> String {
    let (x, z, [w, l]) = (x * 1_000, z * 1_000, DECK);
    let floor = |y: i64, from: i64, to: i64| {
        format!(
            r#"{{"level":0,"y":{y},"polygon":[[-{w},{from}],[{w},{from}],[{w},{to}],[-{w},{to}]]}}"#
        )
    };
    let kind = format!(
        r#"{{"ref":"core-platform@1","hash":"{:064x}","name":"core:platform","form":"point","layer":"solid","door":false,"mesh":false}}"#,
        0x1_2068
    );
    let thing = format!(
        r#"{{"id":"deck","def":"core-platform@1","ref":"core-platform@1","parent":null,"pose":[{x},0,{z},0],
            "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"deck","solids":[],"floors":[{},{}]}}"#,
        floor(DECK_Y, -l, l),
        floor(DECK_Y / 2, l, l + STEP)
    );
    let mut facts = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    for (key, more) in [("kinds", kind), ("things", thing)] {
        let mut all = facts.get(key).unwrap().arr().unwrap().to_vec();
        all.push(json::parse(&more).unwrap());
        member_steps::set(&mut facts, key, J::Arr(all));
    }
    facts.to_json()
}

/// Where `body` last stood: the floor and the place on it.
fn stands(w: &Seeded, body: Id) -> (Id, Vec3) {
    let rows = |p: &replica::effects::Part| match p.rest.get(&answers::BODIES) {
        Some(Value::Array(rows)) => rows
            .iter()
            .filter_map(worldd::bodies::read_row)
            .find(|r| r.0 == body),
        _ => None,
    };
    let (_, pose, _) = (logged_all(w).iter().rev().find_map(rows)).expect("a body row");
    (pose.frame.node, pose.position)
}

/// Whether `body`'s last move is its dance hand in hand, and goes on.
fn dances(w: &Seeded, body: Id) -> bool {
    let all = logged(w);
    let moves = (all.iter().flat_map(|p| p.effects.iter())).flat_map(|e| e.events.iter().flatten());
    let last = moves
        .filter(|ev| ev.name.as_str() == "souls:form-move")
        .rfind(|ev| ev.fields.get(&2) == Some(&body.to_value()));
    match last.and_then(|ev| ev.fields.get(&3)) {
        Some(Value::Map(r)) => {
            matches!(r.get(&2), Some(Value::Bytes(n)) if n.ends_with(b"dance_hand_in_hand"))
                && !r.contains_key(&9)
        }
        _ => false,
    }
}

/// #12068: the partner dance as it is shipped, on a deck of 3 m by 2 m: two who stand along its edge, across from it,
/// in its corner and with one of them on its step are given places on the deck, as far apart as the entry says, and
/// dance there hand in hand. One who is still on the ground beside it is told so, walks up, and gets its place as well.
#[test]
fn i12068_a_partner_dance_at_a_decks_edge_stays_on_the_deck() {
    let d = scratch("dance-on-a-deck");
    let entries = shipped(&d, &["body/humanoid", "together/partner_dance"]);
    let entry = std::fs::read_to_string(entries.join("partner_dance.json")).unwrap();
    let entry = json::parse(&entry).unwrap();
    let row = ["roles", "other", "places", "row_mm"];
    let Some(J::Int(row)) = row.iter().try_fold(&entry, |v, k| v.get(k)) else {
        panic!("how far apart the entry stands the two")
    };
    let row = i64::try_from(*row).unwrap();
    let text = with_deck(TABLE);
    let deck = import_eden::load(&text).unwrap().nodes["deck/floor-0"];
    let w = seed_entries(&d, &text, 2, (TABLE.0 - 4, TABLE.1), Some(&entries));
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let walk = |h: &mut Hand, [x, z]: [i64; 2]| {
        let to = [x * 1_000, DECK_Y * 1_000, z * 1_000].map(int).to_vec();
        let got = h.act("eden:walk", deck, BTreeMap::from([(1, Value::Array(to))]));
        assert_eq!(got.kind, 1, "a walk to ({x}, {z}) on the deck: {got:?}");
    };

    for (what, [a, b], from_below) in [
        ("along the edge", [[-400, -700], [200, -700]], false),
        ("across from the edge", [[0, -700], [0, -200]], false),
        ("in the corner", [[1_200, -700], [800, -300]], true),
        ("one a step down", [[0, 750], [0, 1_300]], false),
    ] {
        // Both begin on the ground, three metres off.
        for (h, z) in hands.iter_mut().zip([0, 2]) {
            h.walk_to(w.ground, v3((TABLE.0 - 3) * M, 0, (TABLE.1 + z) * M));
            assert_eq!(socket_end(&mut h.s).kind, 1, "{what}: on the ground");
        }
        walk(&mut hands[0], a);
        if !from_below {
            walk(&mut hands[1], b);
        }
        let bodies = [body_of(&w, w.souls[0]), body_of(&w, w.souls[1])];
        // Under the open ground, as a Soul's client offers it wherever the two stand.
        let got = hands[0].act(
            "activity:offer",
            w.ground,
            BTreeMap::from([
                (1, pinned_activity(&w, "eden:partner_dance_activity")),
                (2, Value::Text(Name::new("eden:one").unwrap())),
                (3, Value::Array(vec![bodies[1].to_value()])),
            ]),
        );
        assert_eq!(got.kind, 1, "{what}: offered: {got:?}");
        let dance = created_by(&w, &got.entries, "eden:partner_dance_activity@");
        if from_below {
            let got = hands[1].act("activity:accept", dance, BTreeMap::new());
            println!("i12068: {what}, from the ground: {}", got.detail);
            assert_eq!(got.reason, "together.too-far", "{what}: {got:?}");
            walk(&mut hands[1], b);
        }
        let got = hands[1].act("activity:accept", dance, BTreeMap::new());
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        pass(&w, Duration::from_secs(10));
        let at = bodies.map(|b| stands(&w, b));
        println!("i12068: {what}: {at:?}");
        for (node, p) in at {
            assert_eq!(node, deck, "{what}: on the deck");
            let inside = p.x.abs() <= DECK[0] * 1_000
                && (-DECK[1] * 1_000..=(DECK[1] + STEP) * 1_000).contains(&p.z);
            assert!(inside, "{what}: on its boards: {p:?}");
        }
        let apart = sim::spots::flat(at[0].1, at[1].1);
        assert!(
            (apart - row * 1_000).abs() <= 20_000,
            "{what}: {apart} µm apart, the entry says {row} mm"
        );
        for b in bodies {
            assert!(dances(&w, b), "{what}: hand in hand, ten seconds on");
        }
        let got = hands[0].act("activity:leave", dance, BTreeMap::new());
        assert_eq!(got.kind, 1, "{what}: left: {got:?}");
        pass(&w, Duration::from_secs(2));
        // #12053: it is over for the other as well.
        for b in bodies {
            assert!(!dances(&w, b), "{what}: nobody is left in it");
        }
    }
}
