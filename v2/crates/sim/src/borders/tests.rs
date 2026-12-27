use super::*;

const HEDGE: Border = Border {
    thick: 800,
    high: 1_200,
};

/// The boxes meet end to end along `line`, and at each point of it one stands from under the ground to at least the
/// thing's height over it.
fn shuts(line: &[Xz], ground: &dyn Fn(Xz) -> i64) -> Vec<Bar> {
    let bars = bars(&HEDGE, line, &[], ground).expect("boxes");
    assert_eq!(bars[0].ends[0], line[0]);
    assert_eq!(bars[bars.len() - 1].ends[1], line[line.len() - 1]);
    for b in bars.windows(2) {
        assert_eq!(b[0].ends[1], b[1].ends[0], "no gap between two");
    }
    for b in &bars {
        assert!(long(b.ends[0], b.ends[1]) <= LONG);
        for t in 0..=20 {
            let y = ground(between(b.ends[0], b.ends[1], t, 20));
            assert!(b.y[0] < y && b.y[1] >= y + HEDGE.high, "{b:?} at {y}");
        }
    }
    assert!(bars.len() <= BOXES_MOST);
    bars
}

/// How many boxes a line over level ground has.
fn shuts_long(line: &[Xz]) -> usize {
    bars(&HEDGE, line, &[], &|_| 0).expect("boxes").len()
}

#[test]
fn a_box_stands_on_each_straight_stretch() {
    let ring = [[0, 0], [8_000, 0], [8_000, 8_000], [0, 8_000], [0, 0]];
    let bars = shuts(&ring, &|_| 0);
    assert_eq!(bars.len(), 4);
    assert!(bars.iter().all(|b| b.y == [-FOOT, 1_200]));
    // A long one is cut, and a point given twice is none.
    assert_eq!(shuts(&[[0, 0], [0, 0], [40_000, 0]], &|_| 0).len(), 3);
}

#[test]
fn it_goes_up_and_down_with_the_ground() {
    // One in five, then level, then a pit.
    let hill = |[x, _]: Xz| match x {
        ..=10_000 => x / 5,
        10_001..=20_000 => 2_000,
        _ => (2_000 - (x - 20_000)).max(500),
    };
    let bars = shuts(&[[0, 0], [30_000, 0]], &hill);
    assert!(
        bars.iter()
            .all(|b| b.y[1] - b.y[0] <= 2 * RISE + FOOT + HEDGE.high),
        "{bars:?}"
    );
    assert!((10..25).contains(&bars.len()), "{}", bars.len());
    // Across a slope the ground beside its middle counts too.
    let across = |[_, z]: Xz| z / 2;
    let bars = shuts(&[[0, 0], [10_000, 0]], &across);
    assert_eq!((bars.len(), bars[0].y), (1, [-200 - FOOT, 200 + 1_200]));
}

#[test]
fn a_long_one_on_rough_ground_has_no_more_boxes_than_it_may() {
    let rough = |[x, _]: Xz| if x / 1_000 % 2 == 0 { 0 } else { 700 };
    let bars = bars(&HEDGE, &[[0, 0], [900_000, 0]], &[], &rough).expect("boxes");
    assert!((10..=BOXES_MOST).contains(&bars.len()), "{}", bars.len());
    // Many short stretches, and one that alone would take most of them.
    let mut line: Vec<Xz> = (0..400).map(|k| [k * 100, k % 2 * 100]).collect();
    line.push([7_000_000, 0]);
    assert!(shuts_long(&line) <= BOXES_MOST);
}

#[test]
fn an_opening_has_no_box_also_round_a_bend() {
    let line = [[0, 0], [10_000, 0], [10_000, 10_000]];
    let rows = |rows: &[[i64; 2]]| {
        let row = |r: &[i64; 2]| Value::Array(r.map(int).to_vec());
        openings(&Value::Array(rows.iter().map(row).collect()), 20_000)
    };
    let of = |r: &[[i64; 2]]| {
        let bars = bars(&HEDGE, &line, &rows(r).expect("openings"), &|_| 0).expect("boxes");
        bars.iter().map(|b| b.ends).collect::<Vec<_>>()
    };
    let (first, second) = ([[0, 0], [10_000, 0]], [[10_000, 0], [10_000, 10_000]]);
    assert_eq!(of(&[]), [first, second]);
    let gap = [[[0, 0], [4_000, 0]], [[6_000, 0], [10_000, 0]], second];
    assert_eq!(of(&[[5_000, 2_000]]), gap);
    // Round the bend, at an end, and two that run into one another.
    let bend = [[[0, 0], [9_000, 0]], [[10_000, 1_000], [10_000, 10_000]]];
    assert_eq!(of(&[[10_000, 2_000]]), bend);
    let ends = [[[2_000, 0], [10_000, 0]], [[10_000, 0], [10_000, 8_000]]];
    assert_eq!(of(&[[20_000, 4_000], [0, 4_000]]), ends);
    let one = [[[0, 0], [2_000, 0]], [[6_500, 0], [10_000, 0]], second];
    assert_eq!(of(&[[5_000, 3_000], [3_000, 2_000]]), one);
    for bad in [[5_000, 799], [5_000, 20_001], [20_001, 2_000]] {
        let no = rows(&[bad]).unwrap_err().refusal("the hedge");
        assert_eq!(no.0, "border.opening", "{bad:?}");
    }
}

#[test]
fn a_line_that_gives_no_box_or_too_many_is_refused() {
    let no = |line: &[Xz]| {
        bars(&HEDGE, line, &[], &|_| 0)
            .unwrap_err()
            .refusal("the hedge")
    };
    assert_eq!(no(&[]).0, "border.length");
    assert_eq!(no(&[[5, 5], [5, 5]]).0, "border.length");
    assert_eq!(no(&[[0, 0], [LONGEST + 1_000, 0]]).0, "border.length");
    let many: Vec<Xz> = (0..=BOXES_MOST as i64 + 1)
        .map(|k| [k * 100, k % 2 * 100])
        .collect();
    let (name, said) = no(&many);
    assert_eq!(name, "border.length");
    assert!(said.contains("at most 500 of them and 8000 m"), "{said}");
}
