//! #6815: where two sets of tops differ is the box of each top one has and the other has not, and nothing else.
use super::*;

fn cover(x: i64, z: i64, y: i64) -> Surface {
    let s = 2_000_000;
    Surface {
        y,
        ring: vec![[x, z], [x + s, z], [x + s, z + s], [x, z + s]],
    }
}

/// #10197: a ground's fields of two tiles, two cells a side, the second's first height `h` mm.
fn two_tiles(h: i32) -> BTreeMap<u64, Value> {
    let tile = |tx: u64, first: i32| {
        let mut heights = first.to_le_bytes().to_vec();
        (1..9i32).for_each(|k| heights.extend((k * 100).to_le_bytes()));
        Value::Array(vec![
            Value::Uint(tx),
            Value::Uint(0),
            Value::Bytes(heights),
            Value::Bytes(vec![0, 1, 2, 3]),
        ])
    };
    BTreeMap::from([
        (F_TILE_SIZE, Value::Uint(2_000)),
        (F_TILES, Value::Array(vec![tile(0, 0), tile(1, h)])),
    ])
}

#[test]
fn a_ground_read_again_is_what_it_is_and_shares_the_tiles_that_are_as_they_were() {
    let read = |h, last: Option<&Terrain>| {
        let t = Terrain::read(&two_tiles(h), None, last).unwrap();
        t.expect("a terrain")
    };
    let was = read(700, None);
    let (alone, now) = (read(900, None), read(900, Some(&was)));
    assert!(Arc::ptr_eq(&now.tiles[&(0, 0)], &was.tiles[&(0, 0)]));
    assert!(!Arc::ptr_eq(&now.tiles[&(1, 0)], &was.tiles[&(1, 0)]));
    for (x, z) in [(0, 0), (1_500_000, 300_000), (2_000_000, 0), (2_100_000, 1)] {
        assert_eq!(now.height_at(x, z), alone.height_at(x, z), "at {x}, {z}");
        assert_eq!(now.class_at(x, z), alone.class_at(x, z), "at {x}, {z}");
    }
    assert_eq!(now.height_at(2_000_000, 0), Some(900_000));
    assert_eq!(
        was.height_at(2_000_000, 0),
        Some(700_000),
        "the old one stays"
    );
}

#[test]
fn a_ground_read_twice_is_read_once() {
    let text = r#"{"format": "souls/import-eden/1", "kinds": [], "things": [], "doors": [], "places": [],
          "bake": {}, "byRef": {}, "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0,
          "heights": "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA", "classes": "AAECAw=="}]}}"#;
    let im = import_eden::load(text).expect("loads");
    let read = || {
        let t = Terrain::of(&im.tree, im.nodes["ground"]).unwrap();
        t.expect("a terrain")
    };
    let same = |a: &Terrain, b: &Terrain| Arc::ptr_eq(&a.tiles[&(0, 0)], &b.tiles[&(0, 0)]);
    // Other tests of this process read other grounds between two tries, never between all of them.
    assert!((0..100).any(|_| same(&read(), &read())));
    assert_eq!(read().height_at(500_000, 0), Some(500_000));
}

/// #11089: a deck's edges are on it, all four, and its corners. At its greatest x and z a body stood on what lies
/// under the deck: at a quay's edge 6 m down on the sea floor. Past them it reaches [`RIM`] (#11287).
#[test]
fn a_top_is_stood_on_to_the_last_of_every_edge() {
    let sea = Terrain::read(&two_tiles(100), None, None).unwrap();
    let sea = sea.expect("a terrain");
    let (y, end) = (6_000_000, 1_500_000);
    let ring = vec![[0, 0], [end, 0], [end, end], [0, end]];
    let deck = sea.with_tops(&[Surface { y, ring }]);
    let slope = vec![[2_000_000, 0], [3_000_000, 500_000], [2_000_000, 1_000_000]];
    let slope = sea.with_tops(&[Surface { y, ring: slope }]);
    for at in [0, 1, 700_000, end - 1, end] {
        for (x, z) in [(at, 0), (at, end), (0, at), (end, at)] {
            assert_eq!(deck.height_at(x, z), Some(y), "at {x}, {z}");
        }
        let past = end + RIM;
        // The land of this test ends at 0: a top is read past it, a height is not.
        for (x, z) in [(at, past), (past, at), (at, -RIM), (-RIM, at)] {
            assert_eq!(deck.top_over(x, z), Some(y), "at {x}, {z}");
        }
        for (x, z) in [(at, past + 1), (past + 1, at)] {
            assert_eq!(deck.height_at(x, z), sea.height_at(x, z), "at {x}, {z}");
            assert_eq!(deck.top_over(x, z), None, "at {x}, {z}");
        }
    }
    // The corner at x 3 m is a sharp one: it goes out less than its sides would meet, and they with it.
    for (x, z, on) in [
        (3_000_000, 500_000, true),
        (2_500_000, 750_000, true),
        (2_500_000, 250_000, true),
        (2_504_000, 750_000, true),
        (2_504_000, 250_000, true),
        (3_003_500, 500_000, true),
        (2_504_100, 750_000, false),
        (2_504_100, 250_000, false),
        (3_003_600, 500_000, false),
    ] {
        assert_eq!(slope.top_over(x, z).is_some(), on, "at {x}, {z}");
    }
}

/// #11287: a quay that stands at an angle is stood on at its height all along its edge, wherever the whole
/// millimetre a body stops at lies: up to 0.7 mm outside the outline it was read 6 m lower, on the sea floor.
#[test]
fn a_turned_quay_is_stood_on_all_along_its_edge() {
    let sea = Terrain::read(&two_tiles(100), None, None).unwrap();
    let sea = sea.expect("a terrain");
    let y = 6_000_000;
    for degrees in [10, 33, 45, 100, 213] {
        let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
        let turned = |x: f64, z: f64| {
            let (x, z) = (x * cos - z * sin, x * sin + z * cos);
            [x + 1_500_000.0, z + 1_000_000.0]
        };
        let corners = [
            [-400_000.0, -300_000.0],
            [400_000.0, -300_000.0],
            [400_000.0, 300_000.0],
            [-400_000.0, 300_000.0],
        ];
        let um = |p: [f64; 2]| p.map(|v| v.round() as i64);
        for back in [false, true] {
            let mut ring: Vec<Xz> = corners.iter().map(|c| um(turned(c[0], c[1]))).collect();
            if back {
                ring.reverse();
            }
            let quay = sea.with_tops(&[Surface {
                y,
                ring: ring.clone(),
            }]);
            let mut outside = 0;
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                for i in 0..=1_000 {
                    let t = f64::from(i) / 1_000.0;
                    let at = |k: usize| a[k] + (b[k] - a[k]) * t;
                    let [x, z] = turned(at(0), at(1)).map(|v| (v / 1_000.0).round() as i64 * 1_000);
                    outside += usize::from(!holds(&ring, [x, z]));
                    assert_eq!(quay.height_at(x, z), Some(y), "{degrees} degrees, {x}, {z}");
                }
            }
            assert!(
                outside > 100,
                "{degrees} degrees: {outside} outside its outline"
            );
            // A step past its edge there is no quay.
            for c in [[-404_000.0, 0.0], [0.0, 304_000.0]] {
                let [x, z] = um(turned(c[0], c[1]));
                assert_eq!(quay.top_over(x, z), None, "{degrees} degrees");
            }
        }
    }
}

#[test]
fn only_the_tops_that_differ_are_where_the_tops_moved() {
    let raw = Terrain {
        side: 20_000_000,
        tiles: Default::default(),
        tops: Default::default(),
    };
    let (a, b, c) = (
        cover(0, 0, 200_000),
        cover(10_000_000, 0, 200_000),
        cover(0, 30_000_000, 40_000),
    );
    let before = raw.with_tops(&[a.clone(), b.clone()]);
    assert!(
        before
            .tops_moved(&raw.with_tops(&[b.clone(), a.clone()]))
            .is_empty(),
        "the same tops in any order"
    );
    // `b` taken, `c` brought, `a` kept: the boxes of `b` and `c`, in the tops' order.
    let after = raw.with_tops(&[a.clone(), c.clone()]);
    let mut moved = before.tops_moved(&after);
    moved.sort();
    assert_eq!(
        moved,
        vec![
            [-RIM, 30_000_000 - RIM, 2_000_000 + RIM, 32_000_000 + RIM],
            [10_000_000 - RIM, -RIM, 12_000_000 + RIM, 2_000_000 + RIM]
        ]
    );
    // `a` raised: its box, once in each.
    let raised = raw.with_tops(&[cover(0, 0, 300_000), b]);
    assert_eq!(
        before.tops_moved(&raised),
        vec![[-RIM, -RIM, 2_000_000 + RIM, 2_000_000 + RIM]; 2]
    );
    assert!(after.tops_moved(&raw).len() == 2 && raw.tops_moved(&raw).is_empty());
    // One box, two heights: only the height that differs; a top twice against once: the one left over.
    let (low, high) = (cover(0, 0, 100_000), cover(0, 0, 300_000));
    let both = raw.with_tops(&[high.clone(), low.clone()]);
    assert_eq!(
        both.tops_moved(&raw.with_tops(&[low.clone(), cover(0, 0, 200_000)])),
        vec![[-RIM, -RIM, 2_000_000 + RIM, 2_000_000 + RIM]; 2]
    );
    assert!(
        both.tops_moved(&raw.with_tops(&[low.clone(), high]))
            .is_empty()
    );
    let twice = raw.with_tops(&[low.clone(), low.clone()]);
    assert_eq!(twice.tops_moved(&raw.with_tops(&[low])).len(), 1);
}
