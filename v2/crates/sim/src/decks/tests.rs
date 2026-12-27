use super::*;

/// Hills, and a stream along x = 0 where one is given: its half width, its level and how deep its bed lies.
struct Land {
    hills: fn(Xz) -> i64,
    stream: Option<[i64; 3]>,
}

impl Under for Land {
    fn ground(&self, at: Xz) -> i64 {
        let bed = self.stream.filter(|s| at[0].abs() < s[0]);
        bed.map_or_else(|| (self.hills)(at), |[_, level, deep]| level - deep)
    }

    fn water(&self, at: Xz) -> Option<i64> {
        self.stream.filter(|s| at[0].abs() < s[0]).map(|s| s[1])
    }
}

const FLAT: Land = Land {
    hills: |_| 0,
    stream: None,
};
const STREAM: Land = Land {
    hills: |_| 0,
    stream: Some([3_000, -300, 900]),
};
const HUMPED: Deck = Deck {
    width: 3_000,
    rise: 1_400,
    over_water: None,
    platform: 0,
};
const LEVEL: Deck = Deck {
    width: 2_400,
    rise: 0,
    over_water: Some(700),
    platform: 5_000,
};

/// Every plank is stepped onto from the one before: they share its whole edge, and no step is over [`STEP_MOST`].
fn walked(planks: &[Plank], platform: bool) {
    let n = planks.len() - usize::from(platform);
    for k in 1..n {
        let ((y0, a), (y1, b)) = (&planks[k - 1], &planks[k]);
        assert_eq!([a[3], a[2]], [b[0], b[1]], "plank {k}");
        assert!((y1 - y0).abs() <= STEP_MOST, "plank {k}: {y0} to {y1}");
    }
    if platform {
        let ((y0, a), (y1, b)) = (&planks[n - 1], &planks[n]);
        assert_eq!(y0, y1);
        // The end's edge lies on the platform's.
        let mid = |p: Xz, q: Xz| [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
        assert!(long(mid(a[2], a[3]), mid(b[0], b[1])) <= 2);
    }
}

#[test]
fn a_bridge_humps_as_far_as_its_steps_allow() {
    let line = [[-5_000, 0], [5_000, 0]];
    let all = planks(&HUMPED, &line, None, &STREAM).unwrap();
    walked(&all, false);
    let ys: Vec<i64> = all.iter().map(|p| p.0).collect();
    assert_eq!(ys, [120, 270, 382, 457, 494, 494, 457, 382, 270, 120]);
    // One long enough has its whole rise.
    let line = [[-25_000, 0], [25_000, 0]];
    let all = planks(&HUMPED, &line, None, &STREAM).unwrap();
    walked(&all, false);
    assert_eq!(all.iter().map(|p| p.0).max(), Some(1_519));
}

#[test]
fn planks_share_their_corners_in_a_bend_with_a_hump() {
    let line = [[-8_000, 0], [0, 4_000], [9_000, 2_000]];
    for width in [600, 1_500, 3_000, 4_000] {
        let all = planks(&HUMPED, &line, Some(width), &STREAM).unwrap();
        walked(&all, false);
        assert_eq!(all[0].0, 120);
        assert!(all.iter().any(|p| p.0 > 400));
    }
}

/// Lines and lands by the thousand: each is laid so that it can be walked, or refused.
#[test]
fn whatever_is_laid_can_be_walked() {
    let mut seed = 7_u64;
    let mut any = |most: i64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as i64 % (2 * most + 1) - most
    };
    let hills: [fn(Xz) -> i64; 3] = [
        |_| 0,
        |[x, z]| (x + z) / 12,
        |[x, _]| if x > 0 { (6_000 - x).max(0) / 4 } else { 0 },
    ];
    let (mut laid, mut not) = (0, 0);
    for k in 0..6_000 {
        let mut line = vec![[any(20_000), any(20_000)]];
        for _ in 0..1 + k % 4 {
            let last = line[line.len() - 1];
            line.push([last[0] + any(12_000), last[1] + any(12_000)]);
        }
        let land = Land {
            hills: hills[k % 3],
            stream: (k % 2 == 0).then(|| [2_000 + any(1_000), any(300), 800]),
        };
        let deck = if k % 5 == 0 { LEVEL } else { HUMPED };
        let width = 2_600 + any(2_000);
        let Ok(all) = planks(&deck, &line, Some(width), &land) else {
            not += 1;
            continue;
        };
        laid += 1;
        walked(&all, deck.platform > 0);
        let (first, end) = (line[0], line[line.len() - 1]);
        assert!(all[0].0 - land.ground(first) <= END_MOST);
        if deck.over_water.is_none() {
            assert!(all[all.len() - 1].0 - land.ground(end) <= END_MOST);
        }
    }
    assert!(laid > 1_000 && not > 300, "{laid} laid, {not} refused");
}

#[test]
fn a_pier_climbs_to_its_height_and_ends_in_a_platform() {
    struct Lake;
    impl Under for Lake {
        fn ground(&self, [x, _]: Xz) -> i64 {
            -(x - 4_000).max(0) / 4
        }
        fn water(&self, _: Xz) -> Option<i64> {
            Some(-250)
        }
    }
    let line = [[0, 0], [9_000, 0], [14_000, 5_000]];
    let all = planks(&LEVEL, &line, None, &Lake).unwrap();
    walked(&all, true);
    let ys: Vec<i64> = all.iter().map(|p| p.0).collect();
    assert_eq!(ys[..5], [120, 270, 420, 450, 450]);
    assert!(ys[4..].iter().all(|y| *y == 450));
}

#[test]
fn what_cannot_be_walked_is_refused_with_its_place_and_numbers() {
    let on = |deck: &Deck, line: &[Xz], width, land: &Land| {
        let why = planks(deck, line, width, land).unwrap_err();
        let (name, detail) = why.refusal("it");
        assert!(detail.contains("; next: "), "{detail}");
        (name, detail)
    };
    let (name, _) = on(&HUMPED, &[[0, 0], [700, 0]], None, &FLAT);
    assert_eq!(name, "deck.length");
    let (name, _) = on(&HUMPED, &[[0, 0], [7_000, 0]], Some(200), &FLAT);
    assert_eq!(name, "deck.width");
    // It turns back on itself.
    let (name, detail) = on(&HUMPED, &[[0, 0], [9_000, 0], [0, 1_000]], None, &FLAT);
    assert_eq!(name, "deck.bend");
    assert!(detail.contains("its width of 3.0 m"), "{detail}");
    // It begins in the water.
    let deep = Land {
        hills: |_| 0,
        stream: Some([3_000, 600, 900]),
    };
    let (name, detail) = on(&HUMPED, &[[-2_000, 0], [9_000, 0]], None, &deep);
    assert_eq!(name, "deck.end");
    assert!(detail.contains("(-2.0, 0.0) m would lie 1."), "{detail}");
    // A bank too high for its few steps.
    let bank = Land {
        hills: |[x, _]| if x > 1_500 { 900 } else { 0 },
        stream: None,
    };
    let (name, _) = on(&HUMPED, &[[0, 0], [3_000, 0]], None, &bank);
    assert_eq!(name, "deck.end");
}

#[test]
fn two_floors_are_alike_but_for_a_turned_things_rounding() {
    let row = |y: i64, x: i64| {
        let ring = vec![Value::Array(vec![int(x), int(-x)])];
        Value::Array(vec![Value::Array(vec![int(y), Value::Array(ring)])])
    };
    assert!(alike(&row(120, 4_000), &row(121, 3_999)));
    assert!(alike(&row(0, 0), &row(-1, 1)));
    assert!(!alike(&row(120, 4_000), &row(123, 4_000)));
    assert!(!alike(&row(120, 4_000), &Value::Array(Vec::new())));
}
