//! #11544: a thing of a size of its own has its places where it has grown or shrunk to. A bench made larger has its seat
//! as much higher, so one above a body's standing reach is refused as any other is, and a hand reaches for a trestle's
//! top where the top is. One stands as far from the edge of either as beside one of its kind's own size.

use std::collections::BTreeMap;

use replica::encode::{Name, Value};
use replica::ids::{Id, Scope};
use replica::kinds::at_size::{AS_ITS_KIND, at_size, size_of};
use replica::pose::Vec3;
use replica::rules::json::{Value as Json, parse};
use sim::slots::{
    STANDARD_BUILD, STANDARD_REACH, check_place_reach, hand_places::check_hand_place,
};

const BENCH: &str = include_str!("../../../../content/kinds/seating/bench.json");
const TRESTLE: &str = include_str!("../../../../content/kinds/furniture/sawhorse.json");

fn thing() -> Id {
    Id::new(Scope([1; 16]), 1).unwrap()
}

/// The fields of a thing at `ppm` that lists places of its own.
fn fields(ppm: u64) -> BTreeMap<u64, Value> {
    let row = Value::Array([1, 0, 0, 0, 0, 1].map(Value::Uint).to_vec());
    BTreeMap::from([
        (import_eden::F_SLOTS, Value::Array(vec![row])),
        (import_eden::F_SCALE, Value::Uint(ppm)),
    ])
}

fn seats(fields: &BTreeMap<u64, Value>) -> Vec<import_eden::BodySlot> {
    let entries = [("eden:bench".to_owned(), parse(BENCH).unwrap())];
    import_eden::body_slots_of(thing(), "eden:bench", fields, &entries)
}

#[test]
fn a_bench_has_its_seats_at_the_height_it_has() {
    for (ppm, up, out, reached) in [
        (AS_ITS_KIND, 465_000, 574_000, true),
        (400_000, 186_000, 409_300, true),
        (1_500_000, 697_500, 711_250, true),
        (4_000_000, 1_860_000, 1_397_500, true),
        (5_000_000, 2_325_000, 1_672_000, false),
    ] {
        let s = seats(&fields(ppm));
        assert_eq!(s.len(), 2);
        assert_eq!(
            (s[0].at.y, s[0].stand.z, s[0].stand.y),
            (up, out, 0),
            "at {ppm}"
        );
        assert_eq!(s[1].at.x, i64::try_from(400_000 * ppm / 1_000_000).unwrap());
        let r = check_place_reach(thing(), s[0].at.y, &[], STANDARD_REACH);
        assert_eq!(r.is_ok(), reached, "at {ppm}: {r:?}");
        if let Err(e) = r {
            assert_eq!(e.name, "place-out-of-reach");
        }
    }
}

#[test]
fn a_hand_reaches_for_a_trestles_top_where_the_top_is() {
    let own = parse(TRESTLE).unwrap();
    let top = |e: &Json| {
        let (n, _) = (1u64..)
            .zip(e.get("slots").and_then(Json::obj).unwrap())
            .find(|(_, (k, _))| k == "top")
            .unwrap();
        let [x, y, z] = replica::kinds::defined::slot_places(e, n).unwrap()[0];
        Vec3::new(x * 1000, y * 1000, z * 1000)
    };
    // At one and a half its middle is 0.97 m from the shoulder, and an arm reaches 0.95 m.
    for (ppm, reached) in [
        (AS_ITS_KIND, true),
        (1_250_000, true),
        (1_500_000, false),
        (4_000_000, false),
    ] {
        let size = size_of("eden:sawhorse", &fields(ppm), &own);
        assert_eq!(size, ppm);
        let e = at_size(&own, size).unwrap_or_else(|| own.clone());
        let up = top(&own).y * i64::try_from(ppm).unwrap() / 1_000_000;
        assert!((top(&e).y - up).abs() <= 500, "to the nearest mm");
        let r = check_hand_place(thing(), "top", top(&e), &e, STANDARD_BUILD);
        assert_eq!(r.is_ok(), reached, "at {ppm}: {r:?}");
        if let Err(e) = r {
            assert_eq!(e.name, "place-out-of-reach");
        }
    }
}

/// What its places go by otherwise stays: another kind's entry (its own places are listed at its size already), an
/// outline, and an entry whose places it lists none of (a balloon on its course).
#[test]
fn a_thing_whose_places_are_not_its_kinds_keeps_them() {
    let bench = parse(BENCH).unwrap();
    let with = |more: Option<(u64, Value)>| {
        let mut f = fields(2_000_000);
        f.extend(more);
        size_of("eden:bench", &f, &bench)
    };
    assert_eq!(with(None), 2_000_000);
    let lent = Value::Text(Name::new("eden:chair").unwrap());
    assert_eq!(with(Some((import_eden::F_ENTRY, lent))), AS_ITS_KIND);
    let outline = Value::Array(Vec::new());
    assert_eq!(with(Some((import_eden::F_OUTLINE, outline))), AS_ITS_KIND);
    let none = Value::Array(Vec::new());
    assert_eq!(with(Some((import_eden::F_SLOTS, none))), AS_ITS_KIND);
}
