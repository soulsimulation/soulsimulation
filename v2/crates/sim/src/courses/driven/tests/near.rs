//! A steer that lets the thing stand near its point ([`Search::near`], #4932): several come to one place, each leaves the
//! others and their riders room there, and each can drive off again.
use super::roads::road;
use super::*;

/// How far from the point another place will do.
const NEAR: i64 = 6 * M;

/// What the search comes to for a thing of `make` that stands at `from` and is steered to within [`NEAR`] of `to`.
fn comes(ground: &Ground, make: &Make, from: Pose, to: Xz, kept: &[Parked]) -> Found {
    let search = Search::new(ground.clone(), make.clone(), from, to);
    ends(search.near(NEAR, kept.to_vec().into()))
}

fn ends(mut s: Search) -> Found {
    (0..1_000_000).find_map(|_| s.go(8)).expect("it ends")
}

fn end_of(found: Found, what: &str) -> Pose {
    match found {
        Found::Way(way) => way[way.len() - 1],
        other => panic!("{what}: {other:?}"),
    }
}

fn off(a: Xz, b: Xz) -> i64 {
    len([a[0] - b[0], a[1] - b[1]])
}

fn parked(make: &Make, at: Pose) -> Parked {
    let make = make.clone();
    Parked { make, at }
}

/// Two of each, and of two sizes, from places side by side: to a point in the open, and to one close before a wall. The
/// first comes to the point itself, the second within what the steer allows; then either drives off with the other there.
#[test]
fn two_come_to_one_place_and_either_drives_off() {
    let wall = solid(0, 14 * M, 15 * M, 200_000);
    let ground = cut_square(30 * M, std::slice::from_ref(&wall), None);
    let all = [
        (bicycle(), bicycle()),
        (car(), car()),
        (car(), bicycle()),
        (sofa(), car()),
    ];
    for (n, (one, two)) in all.into_iter().enumerate() {
        for to in [[0, 0], [3 * M, 11 * M]] {
            let what = format!("pair {n} to {to:?}");
            let first = end_of(comes(&ground, &one, at(-2, -20, 0), to, &[]), &what);
            assert!(off(first.at, to) <= SQUARE / 2, "{what}: {first:?}");
            let there = parked(&one, first);
            let kept = std::slice::from_ref(&there);
            let then = end_of(comes(&ground, &two, at(2, -20, 0), to, kept), &what);
            println!("driven: {what}: {first:?}, {then:?}");
            assert!(off(then.at, to) <= NEAR, "{what}: {then:?}");
            assert!(there.leaves(&two, then, 0), "{what}: {then:?}");
            for (make, is, other) in [(&one, first, (&two, then)), (&two, then, (&one, first))] {
                let (its, there) = other;
                let solids = [wall.clone(), beside(there, its.middle, its.half, 0)];
                let ground = cut_round_it(30 * M, &solids, None, make, is);
                for (k, s) in make.stands.iter().enumerate() {
                    let q = put(is.at, axes(is.yaw), *s);
                    assert!(ground.open(q), "{what}: place {k} beside it");
                }
                let Found::Way(way) = seek(&ground, make, is, [0, -20 * M]) else {
                    panic!("{what}: it does not drive off");
                };
                drives(&ground, make, &way);
            }
        }
    }
}

/// The point is a hut itself, as whoever names one means it: both come to stand by it.
#[test]
fn two_come_to_stand_by_a_hut() {
    for (hx, hz) in [(M, M), (3 * M / 2, M), (4 * M / 5, 6 * M / 5)] {
        let ground = cut_square(30 * M, &[solid(0, 0, hx, hz)], None);
        for make in [bicycle(), car()] {
            let what = format!("a hut {hx} by {hz}, {:?}", make.half);
            let first = end_of(comes(&ground, &make, at(-4, -20, 0), [0, 0], &[]), &what);
            let there = [parked(&make, first)];
            let then = comes(&ground, &make, at(4, -20, 0), [0, 0], &there);
            println!("driven: {what}: {first:?}, {then:?}");
            let then = end_of(then, &what);
            assert!(
                off(first.at, [0, 0]) <= NEAR && off(then.at, [0, 0]) <= NEAR,
                "{what}"
            );
            assert!(there[0].leaves(&make, then, 0), "{what}: {then:?}");
        }
    }
}

/// Without a place about the point allowed, what is to stand there is no matter of the search: it comes to the point
/// itself, as ever. And with one allowed and nothing there it finds the same way as without.
#[test]
fn a_point_alone_is_come_to_as_ever() {
    let ground = cut_square(30 * M, &[solid(0, 14 * M, 15 * M, 200_000)], None);
    for to in [[0, 0], [3 * M, 11 * M], [3 * M, 13_500_000]] {
        let exact = Search::new(ground.clone(), car(), at(-2, -20, 0), to).asks_room();
        let exact = ends(exact);
        let near = comes(&ground, &car(), at(-2, -20, 0), to, &[]);
        match &exact {
            Found::Full(p) => {
                // Too close before the wall: it goes to the place that is named without it.
                assert!(off(end_of(near, "near").at, *p) <= SQUARE / 2);
            }
            _ => assert_eq!(exact, near, "{to:?}"),
        }
    }
}

/// What comes to stand on its way there is not in its way: it may well be past it before that stands.
#[test]
fn where_another_comes_to_stand_is_crossed_before_it_does() {
    let ground = cut_square(30 * M, &[], None);
    let to = [0, 20 * M];
    let half = parked(&car(), at(0, 0, 90_000));
    let free = comes(&ground, &car(), at(0, -20, 0), to, &[]);
    assert_eq!(comes(&ground, &car(), at(0, -20, 0), to, &[half]), free);
}

/// A bay with room for one: whoever is steered into it second is told that it is taken, with the nearest place that has
/// room. That one is behind the wall of the bay, so it is named and not gone to unasked.
#[test]
fn with_no_other_place_it_is_told_that_it_is_taken() {
    let walls = [
        solid(-2_600_000, 20 * M, 200_000, 9 * M),
        solid(2_600_000, 20 * M, 200_000, 9 * M),
    ];
    let ground = cut_square(30 * M, &walls, None);
    let to = [0, 20 * M];
    let first = end_of(comes(&ground, &car(), at(0, -20, 0), to, &[]), "the first");
    let there = parked(&car(), first);
    let then = comes(&ground, &car(), at(4, -20, 0), to, &[there]);
    println!("driven: a bay with one in it: {then:?}");
    let Found::Taken(other) = then else {
        panic!("{then:?}");
    };
    assert!(other.is_some_and(|p| p[0].abs() > 2_800_000), "{other:?}");
}

/// A yard walled all round, with room for several, and no gate: no way leads to any place in it. Whoever is steered there
/// is named the nearest place it can come to, outside, and comes to it: with nobody in the yard, with one that stands at
/// the point, and with the point a hut in its middle. With another standing outside where it would come to, it is named no
/// place at all.
#[test]
fn with_no_way_to_any_place_there_it_is_named_one_it_can_come_to() {
    let yard = [
        solid(0, 10 * M, 9 * M, 200_000),
        solid(0, 28 * M, 9 * M, 200_000),
        solid(-9 * M, 19 * M, 200_000, 9 * M + 200_000),
        solid(9 * M, 19 * M, 200_000, 9 * M + 200_000),
    ];
    let hut = [&yard[..], &[solid(0, 19 * M, M, M)]].concat();
    let (from, to) = (at(0, -20, 0), [0, 19 * M]);
    let there = parked(&car(), at(0, 19, 0));
    let mut outside = None;
    for (walls, kept, what) in [
        (&yard[..], vec![], "an empty yard"),
        (&yard[..], vec![there.clone()], "one that stands there"),
        (&hut[..], vec![], "a hut in the yard"),
        (&hut[..], vec![there.clone()], "a hut and one beside it"),
    ] {
        let ground = cut_square(40 * M, walls, None);
        let found = comes(&ground, &car(), from, to, &kept);
        println!("driven: {what}: {found:?}");
        let named = match (&found, what) {
            (Found::Kept(p), "one that stands there") => *p,
            (Found::None(Some(p)), _) if what != "one that stands there" => *p,
            _ => panic!("{what}: {found:?}"),
        };
        assert!(named[0].abs() > 9 * M || (named[1] - 19 * M).abs() > 9 * M);
        let end = end_of(comes(&ground, &car(), from, named, &kept), what);
        assert!(off(end.at, named) <= SQUARE / 2, "{what}: {end:?}");
        outside = Some(named);
    }
    let ground = cut_square(40 * M, &yard, None);
    let [x, z] = outside.expect("named");
    let there_too = parked(&car(), Pose { at: [x, z], yaw: 0 });
    let found = comes(&ground, &car(), from, to, &[there, there_too]);
    assert_eq!(found, Found::Taken(None), "both places are others'");
}

/// One after the other to one point, as many as there is room for: each leaves all before it their room, and stands no
/// farther off than the steer allows. The last is told that it is taken.
#[test]
fn as_many_come_there_as_have_room() {
    let ground = cut_square(30 * M, &[], None);
    for (make, name, least) in [(bicycle(), "bicycles", 6), (car(), "cars", 3)] {
        let to = [M, M];
        let mut there: Vec<Parked> = Vec::new();
        loop {
            let from = at(-20, 20 - 4 * there.len() as i64 % 40, 90_000);
            match comes(&ground, &make, from, to, &there) {
                Found::Way(way) => {
                    let end = way[way.len() - 1];
                    assert!(off(end.at, to) <= NEAR, "{name}: {end:?}");
                    assert!(there.iter().all(|k| k.leaves(&make, end, 0)));
                    there.push(parked(&make, end));
                }
                Found::Taken(_) => break,
                other => panic!("{name}: {other:?}"),
            }
        }
        println!("driven: {} {name} come to one point", there.len());
        assert!(there.len() >= least, "{} {name}", there.len());
    }
}

/// On a road the second stands behind the first in the lane, and one that comes the other way has the lane on the other
/// side to itself. With no room left in its lane the next is told so: it is not stood across the road.
#[test]
fn on_a_road_they_stand_one_behind_the_other() {
    let mut ground = cut_square(100 * M, &[], None);
    ground.roads = vec![road(&[[-90, 0], [90, 0]], 8)].into();
    let to = [20 * M, 0];
    let east = |x: i64| at(x, 2, 90_000);
    let first = end_of(comes(&ground, &car(), east(-60), to, &[]), "the first");
    let mut there = vec![parked(&car(), first)];
    let second = end_of(comes(&ground, &car(), east(-70), to, &there), "the second");
    println!("driven: on a road {first:?}, then {second:?}");
    assert!(off(second.at, to) <= NEAR && there[0].leaves(&car(), second, 0));
    assert!(second.at[0] < first.at[0] && (second.at[1] - first.at[1]).abs() < 100_000);
    there.push(parked(&car(), second));
    let west = at(80, -2, 270_000);
    let other = end_of(comes(&ground, &car(), west, to, &there), "the other way");
    assert!(
        other.at[1] < 0 && (other.at[0] - to[0]).abs() < M,
        "{other:?}"
    );
    there.push(parked(&car(), other));
    let third = comes(&ground, &car(), east(-80), to, &there);
    assert!(matches!(third, Found::Taken(Some(_))), "{third:?}");
}

/// Where it comes close to its place and would only turn about there to come to the very point, it ends there, a metre off
/// at most: it comes wherever it comes so to the point itself, and to places it does not.
#[test]
fn close_to_its_place_it_does_not_turn_about() {
    let (mut ways, mut more) = (0, 0);
    for n in 0..6 {
        for make in [car(), sofa()] {
            let Some((ground, from, what)) = super::parked(n, &make) else {
                continue;
            };
            let mut d = Dice(n + 5);
            for _ in 0..3 {
                let to = [0, 1].map(|_| d.roll(-20_000, 20_000) * 1_000);
                let new = || {
                    let s = Search::new(ground.clone(), make.clone(), from, to);
                    s.near(NEAR, Arc::default())
                };
                let (point, found) = (ends(new().exact()), ends(new()));
                let what = format!("{n} ({what}) to {to:?}");
                let Found::Way(way) = &found else {
                    assert_eq!(point, found, "{what}");
                    continue;
                };
                assert!(off(way[way.len() - 1].at, to) <= NEAR, "{what}");
                drives(&ground, &make, way);
                ways += 1;
                if !matches!(point, Found::Way(_)) {
                    println!("driven: {what}: {point:?} to the point");
                    more += 1;
                }
            }
        }
    }
    println!("driven: {ways} ways, {more} of them not to the point itself");
    assert!(ways > 10 && more > 0);
}
