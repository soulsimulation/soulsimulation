//! #7650: [`high_edges`] asks only the waters near a cover ([`waters_near`]); at every point it can ask, those give
//! the same answer as every water.
use super::*;

#[test]
fn the_waters_near_a_cover_answer_as_every_water_does() {
    let water = |ring: Vec<Xz>, line: Vec<Xz>, width: i64| Water {
        place: Id::new(Scope([0; 16]), 1).unwrap(),
        ring,
        line,
        width,
        level: 0,
    };
    let square = |x: i64, z: i64, s: i64| vec![[x, z], [x + s, z], [x + s, z + s], [x, z + s]];
    // A cover 4 m square, and waters about it: a pond touching it, one just beyond reach, one far off; a river
    // passing its corner, one passing just within reach, one far off, one of negative width (wet within half of
    // it all the same) 300 mm off its east edge, and one whose bounds miss the reach by 1 µm.
    let cover: Vec<Xz> = square(0, 0, 4_000_000);
    let waters = vec![
        water(square(4_020_000, 1_000_000, 2_000_000), vec![], 0),
        water(square(4_050_000 + 17, 0, 1_000_000), vec![], 0),
        water(square(90_000_000, 0, 1_000_000), vec![], 0),
        water(
            vec![],
            vec![[-3_000_000, 5_000_000], [5_000_000, -3_000_000]],
            600_000,
        ),
        water(
            vec![],
            vec![[-2_000_000, 4_400_000], [6_000_000, 4_400_000]],
            700_000,
        ),
        water(
            vec![],
            vec![[0, 70_000_000], [9_000_000, 70_000_000]],
            900_000,
        ),
        water(
            vec![],
            vec![[4_300_000, -1_000_000], [4_300_000, 5_000_000]],
            -600_000,
        ),
        water(
            vec![],
            vec![[-1_000_000, 4_350_033], [5_000_000, 4_350_033]],
            600_000,
        ),
    ];
    let near = waters_near(&waters, &cover, 50_000);
    let kept = |k: usize| near.iter().any(|w| std::ptr::eq(*w, &waters[k]));
    assert!(kept(6), "the river of negative width is kept");
    assert!(!kept(7), "the river 1 µm beyond reach is left out");
    assert!(
        near.len() < waters.len(),
        "{} of {} near",
        near.len(),
        waters.len()
    );
    // Every point within 50 mm of the cover's edge, inside or out, every 10 mm along it and every 5 mm across.
    let mut asked = 0;
    for k in 0..4 {
        let (a, b) = (cover[k], cover[(k + 1) % 4]);
        for i in 0..=400 {
            let p = [
                a[0] + (b[0] - a[0]) * i / 400,
                a[1] + (b[1] - a[1]) * i / 400,
            ];
            for off in (-50_000..=50_000).step_by(5_000) {
                for q in [[p[0] + off, p[1]], [p[0], p[1] + off]] {
                    assert_eq!(wet(near.iter().copied(), q), wet(&waters, q), "at {q:?}");
                    asked += 1;
                }
            }
        }
    }
    assert!(asked > 30_000);
    assert!(
        waters.iter().any(|w| wet([w], [4_030_000, 1_500_000])),
        "a near water is wet at the edge"
    );
}
