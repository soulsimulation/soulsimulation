use super::*;

/// #5883 review: walkers to one standing slot of several places join one after another, and a holder leaves while
/// two of them walk. Each keeps the place it was first given for its whole walk (its route is fixed when the walk
/// begins); no two are given one place; a later walker takes the lowest place no walker has and no body stands on.
#[test]
fn i5883_each_walker_keeps_its_place_through_staggered_joins_and_a_leave() {
    let id = |n| Id::new(Scope([0x58; 16]), n).unwrap();
    let (floor, other) = ((id(100), 1), (id(101), 1));
    let (e, c, d, f) = ((id(1), 0), (id(3), 0), (id(4), 0), (id(5), 0));
    let mut aims = BTreeMap::new();
    let none = |_: u32, _: Id| false;
    let all: Vec<u32> = (0..8).collect();
    // a holder stands in place 0: C walks in and is given 1, then D joins (staggered) and is given 2
    let held = &all[1..];
    assert_eq!(
        aim_places(&mut aims, floor, &[c], held, &none),
        vec![(c, 1)]
    );
    assert_eq!(
        aim_places(&mut aims, floor, &[c, d], held, &none),
        vec![(c, 1), (d, 2)]
    );
    // the holder leaves while both walk: place 0 is free again, and neither is moved off its place
    assert_eq!(
        aim_places(&mut aims, floor, &[c, d], &all, &none),
        vec![(c, 1), (d, 2)]
    );
    // E (a lower id) joins after: the lowest place no walker has, not C's
    assert_eq!(
        aim_places(&mut aims, floor, &[e, c, d], &all, &none),
        vec![(e, 0), (c, 1), (d, 2)]
    );
    // C is handed in (its place held, it walks no more): the others keep theirs; F is given the next place no body
    // stands on (someone stands on 3)
    aims.remove(&c);
    let held: Vec<u32> = all.iter().copied().filter(|&k| k != 1).collect();
    let on3 = |k: u32, _: Id| k == 3;
    assert_eq!(
        aim_places(&mut aims, floor, &[e, d, f], &held, &on3),
        vec![(e, 0), (d, 2), (f, 4)]
    );
    // a walker now bound for another seat is given a place there, not its old one
    assert_eq!(
        aim_places(&mut aims, other, &[f], &all, &none),
        vec![(f, 0)]
    );
    assert_eq!(aims[&f], (other.0, other.1, 0));
    // no free place: no aim
    assert_eq!(
        aim_places(&mut BTreeMap::new(), floor, &[f], &[], &none),
        vec![]
    );
}
