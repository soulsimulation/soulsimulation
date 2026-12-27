//! #11395, served, on terrain: a low thing keeps the box it was given when it was put down, so in one world a piece of
//! road put down before and one put down after stand edge to edge at two heights. Whoever walks, rides or carries goes
//! over that edge both ways, and whoever stands, sits or lies on an old low thing is where they were after a restart.
use super::*;

/// Where the two pieces meet, across the bicycle's way: z, mm. The old one is north of it, today's south.
pub(super) const EDGE: i64 = -8_000;
/// How far apart the middles of the two pieces are from their edge: half a road's depth, mm.
const HALF: i64 = 3_000;
/// The box a road had before: as high as its kerbs, µm.
const OLD: i64 = 90_000;

/// The pieces of road in the yard: what each is called, where its middle is and its boxes, as the facts have them.
pub(super) fn pieces(with: With) -> impl Iterator<Item = (&'static str, [i64; 2], String)> {
    let old = format!("[0,0,4000,3000,0,0,{},0,0]", OLD / 1_000);
    let new = with == With::Edge;
    let of = |up: i64| [START[0], EDGE + up * HALF];
    // Out of the way of the carpet and the mat where those are what is looked at.
    let at = if new { of(1) } else { [32_000, -8_000] };
    let today = (today_mm() > 0).then(|| ("road-new", of(-1), today_row()));
    [("road-old", at, old)]
        .into_iter()
        .chain(today.filter(|_| new))
}

/// The shipped road's boxes as a thing of it is put down with now.
fn today() -> Vec<[i64; 7]> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/scenery/road.json");
    let entry = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let Some(Value::Array(rows)) = replica::kinds::defined::solids_of(&entry) else {
        panic!("a road has a box")
    };
    let n = |v: &Value| match v {
        Value::Uint(u) => *u as i64,
        Value::Nint(n) => -1 - *n as i64,
        v => panic!("{v:?}"),
    };
    let row = |r: &Value| match r {
        Value::Array(r) => <[i64; 7]>::try_from(r.iter().map(n).collect::<Vec<_>>()).unwrap(),
        r => panic!("{r:?}"),
    };
    rows.iter().map(row).collect()
}

fn today_mm() -> i64 {
    today()[0][6]
}

fn today_row() -> String {
    let row = |r: &[i64; 7]| format!("[{},0,0]", r.map(|n| n.to_string()).join(","));
    today().iter().map(row).collect::<Vec<_>>().join(",")
}

/// Flat terrain, at height 0, under the whole yard.
pub(super) fn flat() -> json::Value {
    // (nine heights of 0, four bytes each)
    let heights = "A".repeat(48);
    let tiles: Vec<String> = (-3..=2)
        .flat_map(|tz| (-2..=2).map(move |tx| (tx, tz)))
        .map(|(tx, tz)| {
            format!(r#"{{"tx": {tx}, "tz": {tz}, "heights": "{heights}", "classes": "AAAAAA=="}}"#)
        })
        .collect();
    let text = format!(r#"{{"tileM": 64, "tiles": [{}]}}"#, tiles.join(", "));
    json::parse(&text).expect("a ground")
}

/// How high `soul` stands, µm.
fn up(y: &Yard, soul: &Hand) -> i64 {
    where_is(&y.w, body_of(&y.w, soul.soul)).2.y
}

/// `soul` walks over the edge from the old piece to today's and back, `x` mm along it, and stands on each as high as
/// it is.
fn over_and_back(y: &Yard, soul: &mut Hand, x: i64, what: &str) {
    let low = today_mm() * 1_000;
    for (z, high) in [
        (EDGE + HALF, OLD),
        (EDGE - HALF, low),
        (EDGE + HALF, OLD),
        (EDGE + 3 * HALF, 0),
        (EDGE - HALF, low),
        (EDGE - 3 * HALF, 0),
    ] {
        goes(y, soul, [x, z]);
        assert_eq!(up(y, soul), high, "{what}: at ({x}, {z})");
    }
}

#[test]
fn i11395_an_old_piece_of_road_beside_todays_is_walked_ridden_and_carried_over_both_ways() {
    let y = seeded_for("low-edge", 3, With::Edge);
    assert_eq!(
        today_mm(),
        40,
        "SETUP: today's piece is lower than the old one"
    );
    let held = y.load.expect("a box");
    let server = y.serve();
    let [mut ada, mut bea, mut cal] = [0, 1, 2].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    over_and_back(&y, &mut cal, START[0] + 2_500, "on foot");
    goes(&y, &mut cal, [START[0] + 9_000, 0]);

    goes(&y, &mut bea, [HELD[0], HELD[1] + 900]);
    let got = bea.act("test:take", held, BTreeMap::new());
    assert_eq!(got.kind, 1, "in both hands: {got:?}");
    over_and_back(&y, &mut bea, START[0] - 2_500, "with a box in both hands");
    let body = body_of(&y.w, bea.soul);
    assert_eq!(
        where_is(&y.w, held).0,
        Some(body),
        "it is still in their hands"
    );
    goes(&y, &mut bea, [START[0] - 9_000, 0]);

    for (k, to) in [TO, START].into_iter().enumerate() {
        if k == 0 {
            rides_to(&y, &mut ada, to);
        } else {
            let at = Value::Array(to.map(|v| int(v * 1_000)).to_vec());
            let got = ada.act("carrier:steer", y.bicycle, BTreeMap::from([(1, at)]));
            assert_eq!(got.kind, 1, "back it goes: {got:?}");
        }
        y.until(&server, None);
        let at = where_is(&y.w, y.bicycle).2;
        let off = [at.x / 1_000 - to[0], at.z / 1_000 - to[1]];
        assert!(
            off.iter().all(|v| v.abs() < 500),
            "ride {k}: {off:?} mm from there"
        );
        assert_eq!(at.y, 0, "ride {k}: on the ground");
    }
    let waited = y.waited_for();
    assert!(waited.is_empty(), "it waited on the way: {waited:?}");
}

#[test]
fn i11395_who_stands_sits_or_lies_on_an_old_low_thing_is_there_after_a_restart() {
    let y = seeded_for("low-restart", 3, With::Rest);
    let [carpet, mat] = y.low.expect("both");
    let server = y.serve();
    let mut hands = [0, 1, 2].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut hands[0], [32_000, -8_000]);
    assert_eq!(up(&y, &hands[0]), OLD, "SETUP: on the old road");
    goes(&y, &mut hands[1], [CARPET[0] + 3_000, CARPET[1]]);
    let got = hands[1].act("eden:sit", carpet, BTreeMap::new());
    assert_eq!(got.kind, 1, "sits on the carpet: {got:?}");
    goes(&y, &mut hands[2], [MAT[0] + 2_000, MAT[1]]);
    let got = hands[2].act("eden:lie", mat, BTreeMap::new());
    assert_eq!(got.kind, 1, "lies on the mat: {got:?}");
    let all = || {
        y.w.souls
            .iter()
            .take(3)
            .map(|s| where_is(&y.w, body_of(&y.w, *s)))
            .collect::<Vec<_>>()
    };
    let was = all();
    assert_eq!([was[1].0, was[2].0], [Some(carpet), Some(mat)], "SETUP");
    let said = hands.each_ref().map(|h| h.sequence);
    drop(hands);
    drop(server);

    let server = y.serve();
    pass(&y.w, Duration::from_secs(5));
    assert_eq!(all(), was, "each where they were");
    let mut hands = [0, 1, 2].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    // They count on from what they had asked before: the same number again gets the old answer, and nobody goes.
    for (hand, said) in hands.iter_mut().zip(said) {
        hand.sequence = said;
    }
    for hand in &mut hands[1..] {
        hand.send_to("eden:rise", None, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "gets up: {got:?}");
    }
    for (hand, [x, z]) in hands.iter_mut().zip([
        [36_500, -2_000],
        [CARPET[0] + 4_000, CARPET[1]],
        [MAT[0] + 3_000, MAT[1]],
    ]) {
        goes(&y, hand, [x, z]);
        assert_eq!(up(&y, hand), 0, "off it, on the ground");
    }
    drop(server);
}
