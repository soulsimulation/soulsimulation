//! #11905: a walk to the floor of a deck that was laid by its outline alone, in a served world: the deck's own point is the
//! origin of the ground, far from where it lies. `cargo test -p worldd --test edit_served i11905 -- --nocapture`.

use super::*;

/// The deck, from corner to corner, mm: 24 m by 1.8 m, a step up.
const DECK: [[i64; 2]; 2] = [[-52_000, 29_100], [-28_000, 30_900]];
const TOP: i64 = 200;

/// The test world with that deck, as an imported world has one: its pose at the origin, its outline in the world's frame.
fn with_deck() -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let [[x0, z0], [x1, z1]] = DECK;
    let ring = format!("[[{x0},{z0}],[{x1},{z0}],[{x1},{z1}],[{x0},{z1}]]");
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/long-deck@1"));
    let kind = format!(
        r#"{{"ref":"testworld-long-deck@1","hash":"{hash}","name":"test:long_deck","form":"point"}}"#
    );
    let deck = format!(
        r#"{{"id":"long-deck","def":"testworld-long-deck@1","ref":"testworld-long-deck@1","parent":null,
          "pose":[0,0,0,0],"scale_ppm":1000000,"name":"long-deck","worldShape":true,
          "floors":[{{"level":0,"y":{TOP},"polygon":{ring},"tag":"deck","abs":true}}]}}"#
    );
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        let add = match k.as_str() {
            "kinds" => &kind,
            "things" => &deck,
            _ => continue,
        };
        let json::Value::Arr(a) = v else {
            panic!("{k}")
        };
        a.push(json::parse(add).unwrap());
    }
    f.to_json()
}

#[test]
fn i11905_a_walk_to_the_floor_of_a_far_deck_ends_on_it() {
    let d = scratch("tofloor");
    let text = with_deck();
    let deck = import_eden::load(&text).unwrap().nodes["long-deck/floor-0"];
    let w = seed(&d, &text, 1, (-40, 25));
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    // From beside its middle, and once more from where it stands on it.
    for from in ["the ground", "the deck itself"] {
        hand.send("eden:walk", deck, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        // Its body is made by its first intent.
        let body = body_of(&w, w.souls[0]);
        let (on, _, at) = where_is(&w, body);
        println!(
            "to the deck's floor from {from}: {} {}, at {at:?} on {on:?}",
            got.kind, got.reason
        );
        assert_eq!(got.kind, 1, "from {from}: {got:?}");
        assert_eq!(on, Some(deck), "from {from}: it stands on it");
    }
}
