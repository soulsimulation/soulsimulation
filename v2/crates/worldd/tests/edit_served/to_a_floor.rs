//! #11905: a walk to the floor of a deck that was laid by its outline alone, in a served world: the deck's own point is the
//! origin of the ground, far from where it lies. One deck is higher than a step, one is ground cover. `cargo test -p worldd --test edit_served i11905 -- --nocapture`.

use super::*;

/// A level piece of a deck, mm: its height, from which x to which.
type Piece = [i64; 3];
/// Half as wide as each deck is, mm.
const HALF: i64 = 900;
/// Where each deck's middle line lies, z, mm.
const HIGH_Z: i64 = 30_000;
const LOW_Z: i64 = 20_000;
/// From which x to which each deck lies, mm.
const ENDS: [i64; 2] = [-52_000, -28_000];
/// Higher than a step in its middle, and so a floor of its own: up by a lower piece at each end.
const HIGH: [Piece; 3] = [
    [180, -52_000, -49_000],
    [340, -49_000, -31_000],
    [180, -31_000, -28_000],
];
/// No higher than a step: ground cover, walked as the open ground.
const LOW: [Piece; 1] = [[100, -52_000, -28_000]];

/// The test world with both decks, as an imported world has them: the pose at the origin, all else in the world's frame.
fn with_decks() -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/long-deck@1"));
    let kind = format!(
        r#"{{"ref":"testworld-long-deck@1","hash":"{hash}","name":"test:long_deck","form":"path","layer":"surface",
          "door":false,"mesh":false,"slots":0}}"#
    );
    let deck = |name: &str, z: i64, pieces: &[Piece]| {
        let (z0, z1) = (z - HALF, z + HALF);
        let floors: Vec<String> = (pieces.iter())
            .map(|[y, x0, x1]| {
                let ring = format!("[[{x0},{z0}],[{x1},{z0}],[{x1},{z1}],[{x0},{z1}]]");
                format!(r#"{{"level":0,"y":{y},"polygon":{ring},"tag":"deck","abs":true}}"#)
            })
            .collect();
        format!(
            r#"{{"id":"{name}","def":"testworld-long-deck@1","ref":"testworld-long-deck@1","parent":null,
              "pose":[0,0,0,0],"world":[0,0,0,0],"scale_ppm":1000000,"name":"{name}","worldShape":true,
              "shape":{{"path":[[{},{z}],[{},{z}]],"width":{}}},"floors":[{}]}}"#,
            ENDS[0],
            ENDS[1],
            2 * HALF,
            floors.join(",")
        )
    };
    let decks = [
        deck("high-deck", HIGH_Z, &HIGH),
        deck("low-deck", LOW_Z, &LOW),
    ];
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        let json::Value::Arr(a) = v else {
            continue;
        };
        match k.as_str() {
            "kinds" => a.push(json::parse(&kind).unwrap()),
            "things" => a.extend(decks.iter().map(|d| json::parse(d).unwrap())),
            _ => {}
        }
    }
    f.to_json()
}

#[test]
fn i11905_a_walk_to_the_floor_of_a_far_deck_ends_on_it() {
    let d = scratch("tofloor");
    let text = with_decks();
    let nodes = import_eden::load(&text).unwrap().nodes;
    let (high, low) = (nodes["high-deck/floor-0"], nodes["low-deck/floor-0"]);
    let w = seed(&d, &text, 1, (-40, 25));
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    // From the ground between the two, once more from where it stands on each, and from one to the other.
    for (what, deck, on_it, z) in [
        ("the high deck", high, Some(high), HIGH_Z),
        ("the high deck, from it", high, Some(high), HIGH_Z),
        ("the low deck, from the high one", low, None, LOW_Z),
        ("the low deck, from it", low, None, LOW_Z),
        ("the high deck, from the low one", high, Some(high), HIGH_Z),
    ] {
        hand.send("eden:walk", deck, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        // Its body is made by its first intent.
        let body = body_of(&w, w.souls[0]);
        let (on, _, at) = where_is(&w, body);
        println!(
            "#11905 to {what}: {} {}, at {at:?} on {on:?}",
            got.kind, got.reason
        );
        assert_eq!(got.kind, 1, "to {what}: {got:?}");
        // The low one is walked as the open ground, so it is judged by the plan.
        assert!(on_it.is_none() || on == on_it, "to {what}: on {on:?}");
        let [x, z_at] = [at.x / 1_000, at.z / 1_000];
        assert!(
            (ENDS[0]..=ENDS[1]).contains(&x) && (z_at - z).abs() <= HALF,
            "to {what}: at {at:?}"
        );
    }
}
