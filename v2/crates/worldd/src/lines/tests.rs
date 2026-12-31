//! What a line costs while nobody is about it, and when it keeps the world awake (#10182). What it does in a world is in
//! `tests/edit_served/lines.rs`.
use super::*;

const M: i64 = 1_000_000;
const STEP: Micros = 50_000;

/// Ten metres long, going round a block of 200 m by 100 m with a stop on each of two sides, its way read once whole.
fn kept() -> Kept {
    kept_at(0)
}

/// The same `by` µm further along x.
fn kept_at(by: i64) -> Kept {
    let [x, z] = [1_250_000, 5 * M];
    let solid = Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: 3 * M,
        loose: false,
        lying: false,
    };
    let (turn, speed) = (10 * M, 8 * M);
    let make = Make::new(&[solid], Vec::new(), Some(turn), speed).unwrap();
    let section = Section {
        along: vec!["a".into()],
        calls_at: vec!["b".into()],
        hauls: Vec::new(),
        driver: None,
        stands: 20 * M,
        waits: 60 * M,
        returns: false,
        speed,
        turn: Some(turn),
    };
    let way = Drawn {
        line: [[0, 0], [0, 100], [-200, 100], [-200, 0], [0, 0]]
            .map(|[x, z]| [x * M + by, z * M])
            .to_vec(),
        width: 7 * M,
    };
    let stops = [[3_500_000 + by, 50 * M], [-203_500_000 + by, 40 * M]];
    let from = Pose {
        at: [by, 20 * M],
        yaw: 0,
    };
    let first = Car {
        make: make.clone(),
        at: from,
        doors: vec![[1_850_000, 0]],
    };
    let laid = lines::lay(&section, &[first], &way, &stops, |_| 0).unwrap();
    let course = lines::begun(&laid, &make, from, lines::MEET, 0).unwrap();
    let mut under = Under::new(course, Line::new(laid.calls), make, 3 * M, Vec::new()).unwrap();
    under.read = [0, under.table().period];
    Kept {
        found: None,
        under: Some(under),
        lay: false,
        said: Calls::default(),
        put: (Vec3::ZERO, Quat::IDENTITY),
        others: Vec::new(),
        hauls: Vec::new(),
        wrote: None,
        draws: Vec::new(),
        rest: Micros::MIN,
        turning: Micros::MIN,
    }
}

/// It times its steps and prints them; nothing is decided by the clock.
#[test]
#[allow(clippy::disallowed_methods)]
fn i10182_with_nobody_near_a_step_asks_nothing_of_the_world() {
    let mut u = kept().under.unwrap();
    let asked = std::cell::Cell::new(0);
    let met = |_: &Swept| -> Met {
        asked.set(asked.get() + 1);
        None
    };
    let lap = u.table().period;
    let steps = |u: &mut Under| {
        let began = std::time::Instant::now();
        for t in (0..lap).step_by(STEP as usize) {
            std::hint::black_box(u.about(t).count());
            u.step(t, &met).unwrap();
        }
        began.elapsed().as_nanos() / u128::try_from(lap / STEP).unwrap()
    };
    u.nears(false);
    let alone = steps(&mut u);
    assert_eq!(asked.get(), 0, "nobody near: nothing is asked");
    u.nears(true);
    let near = steps(&mut u);
    assert!(
        asked.get() > 0,
        "somebody near: what is in its way is asked"
    );
    assert!(u.stood().is_none(), "nothing in its way: it goes on");
    println!("#10182 a step with nobody near {alone} ns, with somebody near {near} ns");
}

#[test]
fn i10182_a_line_keeps_the_world_awake_for_who_stands_on_its_way() {
    let mut k = kept();
    let at = |p: Xz| move || vec![(p, 300_000)];
    assert!(!k.awake(&|| Vec::new()), "nobody in the world");
    assert!(!k.awake(&at([-100 * M, 50 * M])), "nobody on its way");
    assert!(k.awake(&at([500_000, 70 * M])), "somebody on its way");
    // Something set down stands on its way: it has to brake for that by itself.
    let one = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    k.under.as_mut().unwrap().wall = Some((30 * M, one));
    assert!(k.awake(&|| Vec::new()));
}

/// #10926: one that is driven from its place 4, with nobody there: the world is awake until that is said of it and it has
/// come to its stop, and not for as long as it stands there. One that goes by itself is asked nothing of the kind.
#[test]
fn i10926_a_line_nobody_drives_keeps_the_world_awake_until_it_stands() {
    let thing = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let (slots, here) = (Slots::new(), |_: Id| false);
    let mut k = kept();
    let found = Found {
        section: Section {
            along: vec!["a".into()],
            calls_at: vec!["b".into()],
            hauls: Vec::new(),
            driver: None,
            stands: 20 * M,
            waits: 60 * M,
            returns: false,
            speed: 8 * M,
            turn: None,
        },
        things: Vec::new(),
        way: None,
        stops: Vec::new(),
    };
    k.found = Some(found);
    assert!(!k.turns(&slots, &here, thing) && !k.goes_alone());
    k.found.as_mut().unwrap().section.driver = Some(4);
    assert!(k.turns(&slots, &here, thing), "nobody drives it any more");
    k.under.as_mut().unwrap().line.drives(false);
    assert!(!k.turns(&slots, &here, thing), "said of it");
    assert!(k.goes_alone(), "it goes to its stop");
    let line = &mut k.under.as_mut().unwrap().line;
    line.stands = true;
    assert!(!k.goes_alone() && !k.turns(&slots, &here, thing));
    let before = [500_000, 70 * M];
    assert!(!k.awake(&|| vec![(before, 300_000)]), "it stands there");
}

/// Somebody stands so near before a stop that the thing cannot leave it: it comes to a stand inside its stop, never past
/// it, however far ahead they stand, and goes on once they are gone.
#[test]
fn i10182_it_brakes_at_a_stop_before_its_stand_is_over() {
    let who = Id::new(replica::ids::Scope([7; 16]), 9).unwrap();
    let mut at_stop = 0;
    for ahead in 1..=24 {
        let mut u = kept().under.unwrap();
        let first = u.table().next(0, None, 1)[0];
        let (stop, _) = u.table().at(first.arrives).unwrap();
        let before = [stop.x, stop.z + 5 * M + ahead * M / 2];
        let met = |way: &Swept| -> Met { Some((way.meets(before, 300_000)?, Some(who))) };
        let mut last = 0;
        for t in (0..first.leaves + 20 * M).step_by(STEP as usize) {
            u.step(t, &met).unwrap();
            let (p, _, _) = u.here(t).unwrap();
            assert!(p.z >= last, "it never goes back");
            last = p.z;
        }
        let end = first.leaves + 20 * M;
        assert!(u.stood().is_some_and(|s| s < end), "{ahead}: it stands");
        let (p, _, still) = u.here(end).unwrap();
        assert!(
            still && p.z + 5 * M + 300_000 <= before[1] + 1_000,
            "{ahead}: before them"
        );
        let phase = u.table().phase(end).unwrap().0;
        // At the stop, or before it: or it left before they were in its way at all.
        let left = u.stand(phase).is_none() && p.z > stop.z;
        assert!(
            !left || before[1] - stop.z > 10 * M,
            "{ahead}: rolled off its stop to {}",
            p.z
        );
        at_stop += i32::from(p == stop);
        let held = u.held.expect("for them");
        assert_eq!((held.who, held.free), (who, None));
        u.step(end + STEP, &|_| None).unwrap();
        assert!(
            u.held.is_some_and(|h| h.free.is_some()),
            "{ahead}: its way is free"
        );
    }
    assert!(at_stop > 5, "it stood at its stop {at_stop} times");
}

/// Two whose ways cross keep the world awake: asleep each would go by its course alone, into the other.
#[test]
fn i10182_two_lines_whose_ways_cross_keep_the_world_awake() {
    let one = |n: u64| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let mut lines = Lines::default();
    lines.kept.insert(one(1), kept());
    assert!(!lines.meet(), "one alone");
    lines.kept.insert(one(2), kept_at(300 * M));
    assert!(!lines.meet(), "a street away");
    lines.kept.insert(one(3), kept_at(100 * M));
    assert!(lines.meet(), "one crosses both");
}

/// Whether two of `lines` meet, every stretch of the one compared with every stretch of the other.
fn all_compared(lines: &Lines) -> bool {
    let of = |(going, _): (&Moving, i64)| -> Way {
        let legs = going.table.legs.iter().filter(|l| l.stop.is_none());
        let line = legs.flat_map(|l| [[l.from.x, l.from.z], [l.to.x, l.to.z]]);
        (line.collect(), going.make.reach())
    };
    let ways: Vec<Vec<Way>> = (lines.under_way())
        .map(|(_, u)| u.goings().map(of).collect())
        .collect();
    let near = |(a, far): &Way, (b, r): &Way| lines::apart(a, b) < far + r;
    (0..ways.len()).any(|k| {
        let mut others = ways[k + 1..].iter().flatten();
        others.any(|b| ways[k].iter().any(|a| near(a, b)))
    })
}

/// #6395: two ways of many bends, now far from each other, now side by side, now across: compared piece by piece they come
/// as near as with every stretch of the one compared with every stretch of the other.
#[test]
fn i6395_ways_compared_by_pieces_come_near_as_if_all_were_compared() {
    let mut seed = 7_u64;
    let mut some = |least: i64, most: i64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        least + i64::try_from(seed >> 33).unwrap() % (most - least)
    };
    let (mut near, mut not) = (0, 0);
    for turn in 0..600 {
        let mut way = |points: i64| -> Way {
            let mut p = [some(-20 * M, 20 * M), some(-20 * M, 20 * M)];
            let mut go = [some(-2 * M, 2 * M), some(-2 * M, 2 * M)];
            let line = (0..points).map(|_| {
                go = [0, 1].map(|i: usize| (go[i] + some(-M / 2, M / 2)).clamp(-3 * M, 3 * M));
                p = [p[0] + go[0], p[1] + go[1]];
                p
            });
            (line.collect(), some(M, 6 * M))
        };
        // Of no stretch, of one, of whole pieces and of some more.
        let a = way([0, 2, 17, 33, 70][turn % 5]);
        let b = way(2 + turn as i64 % 90);
        let all = lines::apart(&a.0, &b.0) < a.1 + b.1;
        assert_eq!(come_near(&a, &b), all, "turn {turn}");
        assert_eq!(come_near(&b, &a), all, "turn {turn}, the other way about");
        *(if all { &mut near } else { &mut not }) += 1;
    }
    assert!(near > 100 && not > 100, "{near} come near, {not} do not");
}

/// #6395: the answer is kept from one second to the next, and is that of the lines as they are after everything that
/// changes a way: one more laid, one taken out, one that is under way no more, one laid elsewhere, one that hauls more or
/// fewer, and a clock stopped and started, which changes none.
#[test]
fn i6395_whether_lines_meet_follows_every_change_of_their_ways() {
    let one = |n: u64| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let mut lines = Lines::default();
    let asked = |lines: &Lines, meet: bool, what: &str| {
        assert_eq!(all_compared(lines), meet, "{what}: as the world is");
        assert_eq!(lines.meet(), meet, "{what}: worked out");
        assert_eq!(lines.meet(), meet, "{what}: kept");
    };
    asked(&lines, false, "none");
    lines.kept.insert(one(1), kept());
    lines.kept.insert(one(2), kept_at(300 * M));
    asked(&lines, false, "two, a street apart");
    lines.kept.insert(one(3), kept_at(100 * M));
    asked(&lines, true, "a third laid across both");
    lines.kept.remove(&one(3));
    asked(&lines, false, "taken out again");
    lines.kept.insert(one(3), kept_at(100 * M));
    asked(&lines, true, "brought back");
    let under = lines.take(one(3)).unwrap();
    asked(&lines, false, "put down to be laid again");
    lines.give(one(3), under);
    asked(&lines, true, "under way again");
    let mut stands = lines.take(one(3)).unwrap();
    stands.clock(30 * M, 0, 0).unwrap();
    lines.give(one(3), stands);
    asked(&lines, true, "its clock stopped");
    lines.kept.insert(one(3), kept_at(600 * M));
    asked(&lines, false, "laid elsewhere");
    // A train beside the first, which only what it hauls comes near.
    let mut train = coupled(20_000);
    let behind = std::mem::take(&mut train.behind);
    for l in &mut train.going.table.legs {
        (l.from.x, l.to.x) = (l.from.x + 900 * M, l.to.x + 900 * M);
    }
    lines.kept.get_mut(&one(3)).unwrap().under = Some(train);
    asked(&lines, false, "a train far off, that hauls nothing");
    let hauls = |lines: &mut Lines, b| {
        let kept = lines.kept.get_mut(&one(3)).unwrap();
        kept.under.as_mut().unwrap().behind = b;
    };
    hauls(&mut lines, behind);
    asked(&lines, true, "it hauls two that come near the first");
    hauls(&mut lines, Vec::new());
    asked(&lines, false, "and lets them go");
    // As after a restart: nothing is kept, and the answer is the same.
    let kept = std::mem::take(&mut lines.kept);
    let again = Lines {
        kept,
        ..Lines::default()
    };
    asked(&again, false, "after a start");
}

/// Three things coupled one behind the other on a straight way, going to a stop `at` cm along it, with one behind them and
/// one after it. The way rises 3 in 100 and is level from a little before the last stop on: those behind go up more of it
/// from the one to the other than the first does, and leave sooner to come there with it.
fn coupled(at: i64) -> Under {
    let made = |[x, z]: [i64; 2]| {
        let solid = Solid {
            ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
            y0: 0,
            y1: 2 * M,
            loose: false,
            lying: false,
        };
        Make::new(&[solid], Vec::new(), None, 6 * M).unwrap()
    };
    let section = Section {
        along: vec!["a".into()],
        calls_at: vec!["b".into()],
        hauls: vec!["c".into()],
        driver: None,
        stands: 20 * M,
        waits: 60 * M,
        returns: true,
        speed: 6 * M,
        turn: None,
    };
    let way = Drawn {
        line: vec![[0, 0], [0, 300 * M]],
        width: 3 * M,
    };
    let stops = [[3 * M, 40 * M], [3 * M, at * 10_000], [3 * M, 260 * M]];
    // The middles of the three, and the halves of each.
    let cars: Vec<Car> = [
        (100_000_000, 4_025_000),
        (93_655_000, 2_020_000),
        (89_315_000, 2_020_000),
    ]
    .map(|(z, half)| Car {
        make: made([1_120_000, half]),
        at: Pose { at: [0, z], yaw: 0 },
        doors: vec![[1_300_000, 0]],
    })
    .into();
    let height = |p: Xz| p[1].min(210 * M) * 3 / 100;
    let laid = lines::lay(&section, &cars, &way, &stops, height).unwrap();
    let course = lines::begun(&laid, &cars[0].make, cars[0].at, lines::MEET, 0).unwrap();
    let own = laid.follow(&course).into_iter().zip(&laid.behind);
    let behind = own.map(|(own, b)| {
        let of = Thing {
            id: Id::new(replica::ids::Scope([7; 16]), 100 + b.car as u64).unwrap(),
            make: cars[b.car].make.clone(),
            top: 2 * M,
            doors: Vec::new(),
        };
        let put = (Vec3::ZERO, Quat::IDENTITY);
        Behind::new(&of, 6 * M, own, b.stations.clone(), put).unwrap()
    });
    let behind: Vec<Behind> = behind.collect();
    assert_eq!(behind.len(), 2, "both are coupled");
    let make = cars[0].make.clone();
    let mut u = Under::new(course, Line::new(laid.calls), make, 2 * M, behind).unwrap();
    u.read = [0, u.table().period];
    u
}

/// Each of several things behind one another has a stand of its own at a stop, by some µs another than the first one's.
/// Held there for whoever is before the first, every one of them still stands at it, so their riders can get off.
#[test]
fn i10182_all_of_them_stand_at_a_stop_they_are_held_at() {
    let who = Id::new(replica::ids::Scope([7; 16]), 9).unwrap();
    let mut sooner = 0;
    for at in (16_000..19_000).step_by(37) {
        let mut u = coupled(at);
        let first = u.table().next(0, None, 1)[0];
        let ends = |g: &Moving| g.table.next(first.arrives - M, None, 1)[0].leaves;
        let end = u.behind.iter().map(|b| ends(&b.going)).min().unwrap();
        sooner += i32::from(end < first.leaves);
        let (stop, _) = u.table().at(first.arrives).unwrap();
        let before = [stop.x, stop.z + 4_025_000 + 2 * M];
        let met = |way: &Swept| -> Met { Some((way.meets(before, 300_000)?, Some(who))) };
        let from = first.arrives + 100_000;
        let to = first.leaves + 30 * M;
        for t in (from..to).step_by(STEP as usize) {
            u.step(t, &met).unwrap();
        }
        let phase = u.table().phase(to).unwrap().0;
        assert!(u.stand(phase).is_some(), "{at}: held at the stop");
        for (k, (g, _)) in u.goings().enumerate() {
            let stands = g.table.stopped(to).unwrap().is_some();
            assert!(stands, "{at}: {k} is past its stand");
        }
    }
    println!("#10182 one of those behind was to leave sooner {sooner} times");
    assert!(sooner > 5, "or this shows nothing");
}
