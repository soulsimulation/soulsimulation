//! Things that wander among walls and walkers (#10179), on a made-up yard: never in a wall, never a jump, nothing written
//! while nobody is near, and how often somebody who walks is met all the same, counted.

use std::cell::Cell;

use replica::pose::Vec3;
use replica::roam::{Doing, Moved, TURN, Walk, between, mix};
use replica::time::Micros;

use super::choose::{Check, Choice, in_the_way};
use super::keep::{Look, Mover, look, next_look, onto, stands};
use super::*;

const S: Micros = 1_000_000;
const M: i64 = 1_000_000;
/// A walker's room, µm.
const ROOM: i64 = 340_000;
const WALKS: i64 = 1_400_000;

/// Small and slow, as an entry might say.
const SMALL: Wants = Wants {
    within: 4 * M,
    speed: 250_000,
    hurry: 600_000,
    rest: [3 * S, 9 * S],
    half: 200_000,
};

/// Larger and faster.
const LARGE: Wants = Wants {
    within: 6 * M,
    speed: 700_000,
    hurry: 1_500_000,
    rest: [3 * S, 20 * S],
    half: 450_000,
};

/// A yard 30 m a side with walls in it, each `[x0, z0, x1, z1]`, walkers' room round it included.
struct Yard(Vec<[i64; 4]>);

impl Yard {
    fn new() -> Yard {
        Yard(vec![
            [-9 * M, -M, -5 * M, M],
            [2 * M, 2 * M, 3 * M, 8 * M],
            [4 * M, -9 * M, 11 * M, -4 * M],
            [-3 * M, -12 * M, -2 * M, -6 * M],
        ])
    }

    fn open(&self, p: [i64; 2]) -> bool {
        p.iter().all(|k| k.abs() <= 15 * M)
            && !self
                .0
                .iter()
                .any(|w| p[0] > w[0] && p[0] < w[2] && p[1] > w[1] && p[1] < w[3])
    }
}

impl Ground for Yard {
    fn rest(&self, p: [i64; 2]) -> Option<Vec3> {
        self.open(p).then_some(Vec3::new(p[0], 0, p[1]))
    }

    fn way(&self, from: Vec3, to: [i64; 2]) -> Option<Vec3> {
        let a = flat(from);
        let clear = self.open(a) && self.open(to) && !self.0.iter().any(|w| crosses(a, to, w));
        clear.then_some(Vec3::new(to[0], 0, to[1]))
    }
}

/// Whether the straight line from `a` to `b` has a point inside the wall `w`.
fn crosses(a: [i64; 2], b: [i64; 2], w: &[i64; 4]) -> bool {
    // The parts of the line, as fractions of it, on which it is between the wall's two sides, along x and along z.
    let mut parts = vec![[(0, 1), (1, 1)]];
    for i in 0..2 {
        let (d, lo, hi) = (b[i] - a[i], w[i] - a[i], w[i + 2] - a[i]);
        match d {
            0 if lo < 0 && hi > 0 => {}
            0 => return false,
            _ if d > 0 => parts.push([(lo, d), (hi, d)]),
            _ => parts.push([(-hi, -d), (-lo, -d)]),
        }
    }
    let less = |p: (i64, i64), q: (i64, i64)| {
        i128::from(p.0) * i128::from(q.1) < i128::from(q.0) * i128::from(p.1)
    };
    parts
        .iter()
        .all(|[from, _]| parts.iter().all(|[_, to]| less(*from, *to)))
}

fn some(n: i64, k: i64, lo: i64, hi: i64) -> i64 {
    between(mix(10_179, n, k, 7), lo, hi)
}

fn open_spot(yard: &Yard, n: i64, k: i64, wide: i64) -> [i64; 2] {
    (0..)
        .map(|j| [0, 1].map(|i| some(n, 1_000 * k + 2 * j + i, -wide, wide)))
        .find(|p| yard.open(*p))
        .unwrap()
}

fn chosen(yard: &Yard, seed: u64, home: Vec3, now: Vec3, wants: Wants, stills: Vec<Still>) -> Walk {
    let mut choice = Choice::new(seed, flat(home), now, wants, stills, Vec::new());
    loop {
        if let Some(w) = choice.step(yard) {
            return w;
        }
    }
}

/// A thing of the yard: where it is, when it looks again, how often it was written.
struct Thing {
    wants: Wants,
    home: Vec3,
    moved: Moved,
    look: Micros,
    chosen: Micros,
    seed: u64,
    walks: usize,
    changes: usize,
}

impl Thing {
    fn new(yard: &Yard, n: i64, wants: Wants, t: Micros) -> Thing {
        let [x, z] = open_spot(yard, n, 1, 12 * M);
        let home = Vec3::new(x, 0, z);
        let seed = mix(5, n, 0, 0);
        let walk = chosen(yard, seed, home, home, wants, Vec::new());
        let begins = replica::roam::Reading {
            at: home,
            facing: [0, replica::roam::ONE],
            heads: [0, replica::roam::ONE],
            speed: 0,
            went: 0,
            doing: Doing::Stands,
            sees: None,
        };
        let moved = onto(&begins, t, None, walk.load().unwrap(), &wants, &[], yard);
        Thing {
            wants,
            home,
            moved: moved.expect("it can always begin"),
            look: t,
            chosen: t,
            seed,
            walks: 0,
            changes: 0,
        }
    }

    fn step(&mut self, yard: &Yard, t: Micros, movers: &[Mover], stills: &[Still]) {
        if t < self.look {
            return;
        }
        let now = self.moved.at(t);
        self.look = t + next_look(flat(now.at), movers, &self.wants, WALKS);
        let near: Vec<Still> = stills
            .iter()
            .filter(|s| dist(s.at, flat(self.home)) < self.wants.within + 2 * M)
            .copied()
            .collect();
        let lost = in_the_way(self.moved.roam.walk(), &near, self.wants.half);
        let found = look(&self.moved, t, &self.wants, movers, yard);
        if (lost && t >= self.chosen + 20 * S) || found == Look::Lost {
            self.chosen = t;
            self.seed = mix(self.seed, 1, 0, 0);
            let walk = chosen(yard, self.seed, self.home, now.at, self.wants, near);
            let roam = walk.load().unwrap();
            let moved = onto(&now, t, None, roam, &self.wants, movers, yard);
            self.moved = moved.unwrap_or_else(|| {
                let stood = stands(&now, t, &self.wants, self.seed, yard);
                stood.expect("it can always stand")
            });
            self.walks += 1;
        } else if let Look::Change(c) = found {
            self.moved.change = Some(c);
            self.changes += 1;
        }
    }
}

/// Somebody who walks from place to place, straight through things but never through a wall.
struct Walker {
    n: i64,
    m: Mover,
    trip: i64,
    stands_until: Micros,
    since: Micros,
}

impl Walker {
    fn step(&mut self, yard: &Yard, t: Micros, dt: Micros) {
        if self.m.ahead.is_empty() {
            if t < self.stands_until {
                return;
            }
            self.trip += 1;
            let a = Vec3::new(self.m.at[0], 0, self.m.at[1]);
            let to = open_spot(yard, 100 + self.n, self.trip, 14 * M);
            if yard.way(a, to).is_some() {
                self.m.ahead = vec![to];
                self.m.speed = WALKS;
                self.since = t;
            }
            return;
        }
        let at = self.m.after(dt);
        if at == self.m.ahead[0] {
            self.m.ahead.clear();
            self.m.speed = 0;
            self.stands_until = t + some(self.n, self.trip, 0, 40) * S;
            self.since = t;
        }
        self.m.at = at;
    }
}

/// Near by the squares is near by the distance, to the µm and at nothing.
#[test]
fn within_says_what_the_distance_says() {
    for n in 0..4_000 {
        let c = |k| between(mix(n, k, 0, 7), -3 * M, 3 * M);
        let (a, b) = ([c(0), c(1)], [c(2), c(3)]);
        let d = dist(a, b);
        for most in [d - 1, d, d + 1, 0, -1, c(4)] {
            assert_eq!(within(a, b, most), d <= most, "{a:?} {b:?} {most}");
        }
    }
    assert!(within([5, 5], [5, 5], 0) && !within([5, 5], [5, 5], -1));
}

/// The yard's own test of a line says what looking at many points of it says, but for a corner cut between two of them.
#[test]
fn a_line_crosses_a_wall_or_does_not() {
    let w = [-200, -100, 200, 100];
    let (mut through, mut corners) = (0, 0);
    for n in 0..4_000 {
        let c = |k| between(mix(n, k, 0, 7), -400, 400);
        let (a, b) = ([c(0), c(1)], [c(2), if n % 4 == 0 { c(1) } else { c(3) }]);
        let steps = 4 * dist(a, b).max(1);
        let seen = (0..=steps).any(|k| {
            let inside = |i: usize| {
                let on = a[i] * steps + (b[i] - a[i]) * k;
                on > w[i] * steps && on < w[i + 2] * steps
            };
            inside(0) && inside(1)
        });
        let says = crosses(a, b, &w);
        assert!(says || !seen, "{a:?} {b:?}");
        through += usize::from(says);
        corners += usize::from(says && !seen);
    }
    println!("{through} of 4000 cross it, {corners} at a corner only");
    assert!((500..3_500).contains(&through) && corners * 100 <= through);
}

/// Given a walk with nobody about, each waits its own moment before it turns to go; with somebody walking who can be there
/// soon, none does.
#[test]
fn it_turns_to_go_at_once_when_somebody_comes() {
    let yard = Yard::new();
    let sets_out = |m: &Moved| {
        (1..400)
            .map(|k| k * S / 20)
            .find(|t| m.at(*t).at != m.at(0).at)
    };
    let (mut waited, mut of) = (0, 0);
    for n in 0..60 {
        let thing = Thing::new(&yard, n, if n % 2 == 0 { SMALL } else { LARGE }, 0);
        let walk = thing.moved.roam.walk().clone();
        if walk.places.len() < 2 {
            continue;
        }
        let begins = thing.moved.at(0);
        let [x, z] = flat(thing.home);
        let by = |far: i64, speed| Mover {
            at: [x + far, z - 3 * M],
            ahead: vec![[x + far, z + 3 * M]],
            speed,
            room: 280_000,
        };
        let goes = |movers: &[Mover]| {
            let roam = walk.clone().load().unwrap();
            let moved = onto(&begins, 0, None, roam, &thing.wants, movers, &yard);
            sets_out(&moved.expect("it can always begin")).expect("it goes")
        };
        let (alone, far) = (goes(&[]), goes(&[by(60 * M, WALKS)]));
        assert_eq!(alone, far, "thing {n}: somebody far away is nobody");
        let met = goes(&[by(2 * M, WALKS)]);
        assert!(met <= TURN + S / 10, "thing {n} sets out after {met}");
        waited += usize::from(alone > TURN + S / 2);
        of += 1;
    }
    assert!(waited * 2 > of && of >= 50, "{waited} of {of} wait");
}

/// A kind that never rests as long as two turns take is given a walk by few clocks too.
#[test]
fn a_kind_with_short_rests_needs_no_more_clocks() {
    struct Laid(Yard, Cell<usize>);
    impl Ground for Laid {
        fn rest(&self, p: [i64; 2]) -> Option<Vec3> {
            self.0.rest(p)
        }
        fn way(&self, from: Vec3, to: [i64; 2]) -> Option<Vec3> {
            self.0.way(from, to)
        }
        fn compared(&self, n: usize) {
            self.1.set(self.1.get() + n);
        }
    }
    let ground = Laid(Yard::new(), Cell::new(0));
    for rest in [[2 * S, 2 * S], [2 * S, 3 * S], [3 * S, 9 * S]] {
        let wants = Wants { rest, ..SMALL };
        let (mut all, mut most) = (0, 0);
        for n in 0..100 {
            let thing = Thing::new(&ground.0, n, wants, 0);
            let roam = thing.moved.roam.walk().clone().load().unwrap();
            ground.1.set(0);
            onto(&thing.moved.at(0), 0, None, roam, &wants, &[], &ground).expect("it can begin");
            let laid = ground.1.get() / 1_000;
            (all, most) = (all + laid, most.max(laid));
        }
        println!("rests {rest:?}: {all} clocks more for 100 walks, {most} for one");
        assert!(all <= 1_000, "{rest:?}: {all}");
    }
}

#[test]
fn no_way_goes_through_a_wall() {
    let yard = Yard::new();
    let (mut few, mut places) = (0, 0);
    for n in 0..120 {
        let wants = if n % 2 == 0 { SMALL } else { LARGE };
        let thing = Thing::new(&yard, n, wants, 0);
        let count = thing.moved.roam.walk().places.len();
        places += count;
        few += usize::from(count < 3);
        for (k, r) in thing.moved.window(0, S / 5, 5 * 1_800).iter().enumerate() {
            assert!(yard.open(flat(r.at)), "thing {n} after {k}: {r:?}");
            let far = dist(flat(r.at), flat(thing.home));
            assert!(far <= wants.within + choose::BOW, "{far} um from home");
        }
    }
    println!("places: {places} for 120 things, {few} have fewer than three");
    assert!(few <= 6, "{few}");
}

/// A walk holds on the ground it was chosen on, and no longer once a wall stands across one of its ways or on one of its
/// places.
#[test]
fn a_walk_is_found_out_when_a_wall_is_put_in_its_ways() {
    let holds = |walk: &Walk, yard: &Yard| {
        let mut check = Check::default();
        loop {
            if let Some(holds) = check.step(walk, yard) {
                return holds;
            }
        }
    };
    let mut across = 0;
    for n in 0..60 {
        let mut yard = Yard::new();
        let thing = Thing::new(&yard, n, if n % 2 == 0 { SMALL } else { LARGE }, 0);
        let walk = thing.moved.roam.walk();
        assert!(holds(walk, &yard), "case {n}");
        let [a, .., b] = &walk.places[..] else {
            continue;
        };
        let at = match n % 3 {
            0 => flat(*b),
            _ => [(a.x + b.x) / 2, (a.z + b.z) / 2],
        };
        let half = 100_000;
        yard.0
            .push([at[0] - half, at[1] - half, at[0] + half, at[1] + half]);
        assert!(!holds(walk, &yard), "case {n}");
        across += 1;
    }
    assert!(across >= 50, "{across}");
}

/// Work in one step of a choice or of a check is bounded: one place, and one short piece of a way or one straight way from
/// where the thing is.
#[test]
fn one_step_asks_for_little_ground() {
    /// What was asked: how many places and ways, and the longest way, µm.
    struct Counts(Yard, Cell<(usize, i64)>);
    impl Counts {
        fn asked(&self, long: i64) {
            let (n, most) = self.1.get();
            self.1.set((n + 1, most.max(long)));
        }
    }
    impl Ground for Counts {
        fn rest(&self, p: [i64; 2]) -> Option<Vec3> {
            self.asked(0);
            self.0.rest(p)
        }
        fn way(&self, from: Vec3, to: [i64; 2]) -> Option<Vec3> {
            self.asked(dist(flat(from), to));
            self.0.way(from, to)
        }
    }
    let wide = Wants {
        within: 15 * M,
        ..SMALL
    };
    let ground = Counts(Yard(Vec::new()), Cell::default());
    let home = Vec3::new(0, 0, 0);
    let mut choice = Choice::new(7, [0, 0], home, wide, Vec::new(), Vec::new());
    let mut steps = 0;
    let walk = loop {
        ground.1.set((0, 0));
        let walk = choice.step(&ground);
        let (asked, long) = ground.1.get();
        assert!(asked <= 2 && long <= 4 * M, "{asked} asked, {long} um");
        steps += 1;
        if let Some(walk) = walk {
            break walk;
        }
    };
    assert!(walk.places.len() > 4 && steps > 100, "{steps} steps");
    let mut check = Check::default();
    loop {
        ground.1.set((0, 0));
        let holds = check.step(&walk, &ground);
        let (asked, long) = ground.1.get();
        assert!(asked <= 2 && long <= 4 * M, "{asked} asked, {long} um");
        if let Some(holds) = holds {
            assert!(holds);
            break;
        }
    }
}

/// What was just placed takes its first step within seconds, whenever it was placed, many placed in one moment each in
/// their own time, and at the first place it comes to it stands no longer than it ever rests. `ROAM_FIRST` sets how many
/// are placed.
#[test]
fn what_is_just_placed_sets_out_within_seconds_and_not_all_at_once() {
    const DT: Micros = S / 20;
    let many = std::env::var("ROAM_FIRST")
        .ok()
        .and_then(|n| n.parse().ok());
    let many = many.unwrap_or(300);
    let (open, walls) = (Yard(Vec::new()), Yard::new());
    // How long each stood, by whole ticks, and then at the first place it came to, ms.
    let (mut stood, mut there) = (Vec::new(), Vec::new());
    let (mut alone, mut long) = (0, 0);
    for n in 0..many {
        let yard = if n % 4 == 3 { &walls } else { &open };
        let wants = if n % 5 == 4 { LARGE } else { SMALL };
        let t = 1_798_118_640 * S + some(n, 1, 0, 100_000_000) * 1_000;
        let thing = Thing::new(yard, n, wants, t);
        if thing.moved.roam.walk().places.len() < 2 {
            alone += 1;
            continue;
        }
        let ms = |k: usize| k as i64 * DT / 1_000;
        let read = thing.moved.window(t, DT, (200 * S / DT) as usize);
        let goes = |r: &replica::roam::Reading| r.speed > 0;
        let first = read.iter().position(goes).expect("it goes");
        stood.push(ms(first));
        let on = &read[first..];
        let stops = on.iter().position(|r| !goes(r)).expect("it stops");
        let again = on[stops..].iter().position(goes);
        let stands = ms(again.expect("it goes on"));
        there.push(stands);
        long += usize::from(stands > wants.rest[1] / 1_000 + 50);
        for w in read.windows(2) {
            let gone = dist(flat(w[0].at), flat(w[1].at));
            assert!(
                gone <= wants.speed * 13 / 10 * DT / S + 10,
                "{n}: {gone} um"
            );
        }
    }
    let mut ticks = std::collections::BTreeMap::new();
    for ms in &stood {
        *ticks.entry(*ms).or_insert(0) += 1;
    }
    let most = ticks.values().copied().max().unwrap_or(0);
    stood.sort_unstable();
    there.sort_unstable();
    let over = |all: &[i64], s: i64| all.iter().filter(|ms| **ms > s * 1_000).count();
    let (longest, middle) = (stood[stood.len() - 1], stood[stood.len() / 2]);
    println!(
        "{} first walks, {alone} with nowhere to go: they stood {middle} ms (the middle one), {longest} ms the longest; {} \
         over 5 s, {} over 25 s; at most {most} took the first step in one tick",
        stood.len(),
        over(&stood, 5),
        over(&stood, 25)
    );
    println!(
        "then at the first place they came to: {} ms (the middle one), {} ms the longest; {} over 25 s, {long} longer than \
         they ever rest",
        there[there.len() / 2],
        there[there.len() - 1],
        over(&there, 25)
    );
    assert!(alone * 20 <= many, "{alone} of {many} have nowhere to go");
    assert!(longest <= 4_050, "one stood {longest} ms");
    assert!(most * 10 <= stood.len(), "{most} in one tick");
    assert!(long * 50 <= stood.len(), "{long} stand long at the first");
}

#[test]
fn the_same_ground_makes_the_same_walk_and_another_seed_another() {
    let yard = Yard::new();
    let home = Vec3::new(0, 0, 0);
    let walk = |seed| chosen(&yard, seed, home, home, SMALL, Vec::new());
    assert_eq!(walk(3), walk(3));
    assert_ne!(walk(3).places, walk(4).places);
}

#[test]
fn nobody_near_is_nothing_written() {
    let yard = Yard::new();
    let mut thing = Thing::new(&yard, 1, SMALL, 0);
    let mut looks = 0;
    for t in (0..24 * 3_600).map(|s| s * S) {
        looks += usize::from(t >= thing.look);
        thing.step(&yard, t, &[], &[]);
    }
    assert_eq!((thing.walks, thing.changes), (0, 0));
    assert!(looks <= 8_641, "{looks} looks a day");
}

#[test]
fn one_who_comes_to_it_finds_it_standing() {
    let yard = Yard(Vec::new());
    for n in 0..60 {
        let mut thing = Thing::new(&yard, n, SMALL, 0);
        let start = 60 * S + some(n, 3, 0, 60) * S;
        let here = flat(thing.moved.at(start).at);
        let from = [here[0] + 6 * M, here[1] + some(n, 4, -3, 3) * M];
        // To a metre from where it was when they set out.
        let d = dist(here, from);
        let to = [0, 1].map(|k| here[k] + (from[k] - here[k]) * 900 / (d / 1_000));
        let mut m = Mover {
            at: from,
            ahead: vec![to],
            speed: WALKS,
            room: ROOM,
        };
        let mut t = start;
        while !m.ahead.is_empty() {
            thing.step(&yard, t, std::slice::from_ref(&m), &[]);
            m.at = m.after(S / 10);
            if m.at == to {
                m.ahead.clear();
                m.speed = 0;
            }
            t += S / 10;
        }
        thing.step(&yard, t, std::slice::from_ref(&m), &[]);
        let now = thing.moved.at(t + 5 * S);
        assert_eq!(now.doing, Doing::Waits, "case {n}: {now:?}");
        let far = dist(flat(now.at), to);
        assert!(far <= 1_500_000, "case {n}: {far} um away");
        let sees = now.sees.expect("it looks at them");
        let d = [to[0] - now.at.x, to[1] - now.at.z];
        assert!(sees[0] * (d[0] / 1_000) + sees[1] * (d[1] / 1_000) > 0);
        assert!(thing.changes <= 3, "case {n}: {} changes", thing.changes);
    }
}

/// Somebody sets out right beside it and stops where it is: it gets away, and keeps away.
#[test]
fn one_who_stops_right_on_it_has_room_again() {
    let yard = Yard(Vec::new());
    for n in 0..60 {
        let mut thing = Thing::new(&yard, n, if n % 3 == 0 { LARGE } else { SMALL }, 0);
        let start = 60 * S + some(n, 3, 0, 60) * S;
        let here = flat(thing.moved.at(start).at);
        let aside = |k: i64, far: i64| here[k as usize] + some(n, 5 + k, -far, far);
        let mut m = Mover {
            at: [aside(0, M), aside(1, M)],
            ahead: vec![[aside(0, M / 4), aside(1, M / 4)]],
            speed: WALKS,
            room: ROOM,
        };
        let mut stood = 0;
        for k in 0..200 {
            let t = start + k * S / 10;
            thing.step(&yard, t, std::slice::from_ref(&m), &[]);
            if m.ahead.is_empty() {
                stood += 1;
                let gap = dist(flat(thing.moved.at(t).at), m.at) - ROOM - thing.wants.half;
                assert!(stood < 45 || gap >= 0, "case {n}, {stood}: {gap} um");
            } else {
                let to = m.ahead[0];
                m.at = m.after(S / 10);
                if m.at == to {
                    m.ahead.clear();
                    m.speed = 0;
                }
            }
        }
        assert!(thing.changes <= 6, "case {n}: {} changes", thing.changes);
    }
}

/// Twelve things and eight walkers for some hours: what is met, how often and why, and what is written.
#[test]
fn walkers_are_hardly_ever_met() {
    const HOURS: i64 = 4;
    const DT: Micros = S / 10;
    let yard = Yard::new();
    let mut things: Vec<Thing> = (0..12)
        .map(|n| Thing::new(&yard, 200 + n, if n < 10 { SMALL } else { LARGE }, 0))
        .collect();
    let mut walkers: Vec<Walker> = (0..8)
        .map(|n| Walker {
            n,
            m: Mover {
                at: open_spot(&yard, 300 + n, 1, 14 * M),
                ahead: vec![],
                speed: 0,
                room: ROOM,
            },
            trip: 0,
            stands_until: 0,
            since: 0,
        })
        .collect();
    let mut last: Vec<_> = things.iter().map(|x| x.moved.at(0)).collect();
    // Meetings with somebody who walks: those who had set out less than AHEAD before, the others; and with a still one.
    let (mut began, mut others, mut still, mut time) = (0, 0, 0, 0);
    let mut meets = [[false; 8]; 12];
    let mut passes = 0;
    for t in (0..HOURS * 3_600 * S / DT).map(|k| k * DT) {
        for w in &mut walkers {
            w.step(&yard, t, DT);
        }
        let movers: Vec<Mover> = walkers.iter().map(|w| w.m.clone()).collect();
        let stills: Vec<Still> = walkers
            .iter()
            .filter(|w| w.m.ahead.is_empty() && t - w.since >= 4 * S)
            .map(|w| Still {
                at: w.m.at,
                room: ROOM,
            })
            .collect();
        for (i, thing) in things.iter_mut().enumerate() {
            thing.step(&yard, t, &movers, &stills);
            let now = thing.moved.at(t);
            let gone = dist(flat(last[i].at), flat(now.at));
            let fastest = thing.wants.hurry.max(thing.wants.speed) * 13 / 10;
            assert!(gone <= fastest * DT / S + 10, "thing {i} at {t}: {gone} um");
            assert!(
                yard.open(flat(now.at)),
                "thing {i} at {t} in a wall: {now:?}"
            );
            last[i] = now;
            for (k, w) in walkers.iter().enumerate() {
                let d = dist(w.m.at, flat(now.at));
                passes += usize::from(d < 2 * M);
                let meet = d < ROOM + thing.wants.half;
                time += usize::from(meet);
                if meet && !meets[i][k] {
                    if w.m.ahead.is_empty() {
                        still += 1;
                    } else if t - w.since < keep::AHEAD {
                        began += 1;
                    } else {
                        others += 1;
                    }
                }
                meets[i][k] = meet;
            }
        }
    }
    let written: usize = things.iter().map(|x| x.changes).sum();
    let walks: usize = things.iter().map(|x| x.walks).sum();
    let trips: i64 = walkers.iter().map(|w| w.trip).sum();
    println!(
        "{HOURS} h, 12 things, 8 walkers, {trips} walks: within 2 m for {} s; met {began} who had just set out, {others} \
         others, {still} standing, {} s in all; written {written} changes, {walks} walks",
        passes / 10,
        time / 10
    );
    assert!(others <= 5, "{others} walkers met");
}
