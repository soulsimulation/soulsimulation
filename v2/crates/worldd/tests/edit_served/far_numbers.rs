//! Served: a place outside the world that a command names is refused by name, and the world and who sent it go on. A Soul
//! that walks, one that rows a library's boat, one that drives a cart of a creator's own and the creator each name one,
//! and then a place there is, which is taken. Sent again after a restart, it is refused again.

use super::*;

const REFUSED: &str = "intent.int-out-of-range";

fn place(v: i64) -> Value {
    Value::Array(vec![int(v); 3])
}

/// The world is there, and `soul` walks where it is sent.
fn walks(shore: &Shore, soul: &mut Hand, [x, z]: [i64; 2]) {
    soul.walk_to(shore.w.ground, v3(x * 1_000, 0, z * 1_000));
    let got = socket_end(&mut soul.s);
    assert_eq!(got.kind, 1, "an ordinary walk: {got:?}");
}

#[test]
fn a_place_outside_the_world_is_refused_by_name_and_the_world_goes_on() {
    let shore = seeded_for("far-numbers", 3);
    let served = shore.serve();
    let ground = shore.w.ground;
    let boat = shore.place(1, "eden:rowing_boat", MOORED);
    let cart = shore.makes(2, &super::own::cart_driven(), [-12_000, -100_000]);
    let mut hands = [0, 1, 2].map(|k| Hand::new(&shore.socket, &shore.w, shore.w.souls[k]));
    let [walker, rower, driver] = &mut hands;
    for (soul, form, on) in [
        (&mut *rower, "eden:ride", boat),
        (&mut *driver, "yard:ride", cart),
    ] {
        let got = soul.act(form, on, BTreeMap::new());
        assert_eq!(got.kind, 1, "{form}: {got:?}");
    }
    let refused = |got: Got, what: &str| {
        assert_eq!(got.reason, REFUSED, "{what}: {got:?}");
        assert!(got.detail.contains("100000000000 µm"), "{what}: {got:?}");
    };
    for v in [i64::MIN, -100_000_000_001, 100_000_000_001, i64::MAX] {
        let to = BTreeMap::from([(1, place(v))]);
        refused(walker.act("eden:walk", ground, to.clone()), "a walk");
        let to = BTreeMap::from([(1, Value::Array(vec![int(v); 2]))]);
        refused(rower.act("carrier:steer", boat, to.clone()), "the boat");
        refused(driver.act("carrier:steer", cart, to.clone()), "the cart");
        refused(rower.act("carrier:land", boat, to), "a landing");
    }
    // Inside that range what each command says of it is as it was.
    let most = BTreeMap::from([(1, Value::Array(vec![int(100_000_000_000); 2]))]);
    let got = rower.act("carrier:steer", boat, most.clone());
    assert_eq!(got.reason, "out-of-bounds", "{got:?}");
    let got = driver.act("carrier:steer", cart, most);
    assert!(got.kind == 2 && got.reason != REFUSED, "{got:?}");
    let got = steer(rower, boat, OUT);
    assert_eq!(got.kind, 1, "rowed out: {got:?}");
    let got = steer(driver, cart, [-12_000, -95_000]);
    assert_eq!(got.kind, 1, "driven: {got:?}");
    walks(&shore, walker, [-3_000, -100_000]);

    // The world is started again, and what was sent is sent again as the gateway does: refused once more.
    drop(served);
    let _served = shore.serve();
    let sequence = walker.sequence;
    let mut walker = Hand::new(&shore.socket, &shore.w, shore.w.souls[0]);
    walker.sequence = sequence;
    let to = BTreeMap::from([(1, place(i64::MAX))]);
    refused(walker.act("eden:walk", ground, to), "after a restart");
    walks(&shore, &mut walker, [0, -100_000]);
}

#[test]
fn a_creators_thing_outside_the_world_is_refused_by_name_and_the_world_goes_on() {
    let shore = seeded_for("far-things", 1);
    let _served = shore.serve();
    let boat = shore.place(1, "eden:rowing_boat", MOORED);
    let mut soul = Hand::new(&shore.socket, &shore.w, shore.w.souls[0]);
    let mut seq = 1;
    for v in [i64::MIN, i64::MAX] {
        let far = Spot {
            position: v3(v, 0, v),
            ..shore.spot([0; 2])
        };
        let node = Ref::Node(boat);
        for op in [
            Op::Move { node, at: far },
            Op::Set {
                node,
                field: 27,
                to: Value::Array(vec![Value::Array(vec![int(1), int(v)])]),
            },
        ] {
            seq += 1;
            let got =
                member_bay::try_edit_from(&shore.w, &shore.socket, shore.author, seq, &[op], true);
            assert_eq!(got.reason, REFUSED, "{got:?}");
        }
    }
    let node = Ref::Node(boat);
    let at = shore.spot(OUT);
    shore.edit(seq + 1, Op::Move { node, at });
    walks(&shore, &mut soul, [-3_000, -100_000]);
}
