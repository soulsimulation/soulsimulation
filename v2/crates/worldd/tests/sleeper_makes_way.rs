//! #11528: whoever fell asleep on the floor before the only way out of somewhere, or into it, shuts nobody in: once
//! somebody wants through, the world walks the sleeper aside in their sleep, and they lie down again, asleep since when
//! they were. Never one who is awake, nor when there is another way or nowhere to lie.
//! `cargo test -p worldd --test sleeper_makes_way`.

#[path = "../../sim/tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;

use common::{Piece, id, land, town_of};
use replica::effects::{Actor, Effect};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Frame, Quat, Vec3};
use sim::controller::Stance;
use sim::links::{End, Kind, Link};
use sim::walk::town::Town;
use skills::wind_down::{State, Word};
use worldd::bodies::{Ask, Asked, Bodies};

const TICK: i64 = 50_000;
const S: i64 = 1_000_000;
/// Whose walk it is, and who sleeps.
const WALKER: u64 = 8_001;
const SLEEPER: u64 = 8_101;

/// A place with one way out that is `wide` µm across, its end outside and its end inside.
struct Place {
    town: Town,
    way: Link,
    out: End,
    inn: End,
    /// Which side of each end is away from the way.
    so: i64,
    si: i64,
}

fn dist(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

/// `along` µm from the middle of `e` toward its second corner, and `out` µm square to it, to the side of `s`.
fn off(e: &End, s: i64, along: i64, out: i64) -> Vec3 {
    let (m, dx, dz) = (e.middle(), e.b.x - e.a.x, e.b.z - e.a.z);
    let len = dist(e.a, e.b);
    let at = |n: i64, d: i64| i64::try_from(i128::from(n) * i128::from(d) / i128::from(len)).unwrap();
    Vec3::new(
        m.x + at(dx, along) - s * at(dz, out),
        m.y,
        m.z + at(dz, along) + s * at(dx, out),
    )
}

/// A deck `wide` mm across, its pieces each a step higher or lower than the next.
fn deck(pieces: &[(i64, i64, i64)], wide: i64) -> Town {
    let half = wide / 2;
    let of = |&(high, from, to): &(i64, i64, i64)| -> Piece { (high, from, to, -half, half) };
    let pieces: Vec<Piece> = pieces.iter().map(of).collect();
    let ends = (pieces[0].1, pieces[pieces.len() - 1].2);
    let im = import_eden::load(&land(&pieces, ends, wide)).expect("loads");
    town_of(im, b"souls/sleeper-makes-way/2").0
}

impl Place {
    /// `town`'s way between the open ground and a floor that is `wide` µm across, the one farthest along x.
    fn of(town: Town, wide: i64) -> Place {
        let ground = town.ground;
        let ends = |l: &Link| {
            let (a, b) = (l.ends[0]?, l.ends[1]?);
            let (out, inn) = if a.floor == ground { (a, b) } else { (b, a) };
            let ways = matches!(l.kind, Kind::Doorway | Kind::Step);
            (ways && l.width == wide && out.floor == ground && inn.floor != ground)
                .then(|| (l.clone(), out, inn))
        };
        let (way, out, inn) = (town.buildings.iter().flat_map(|b| &b.links))
            .filter_map(ends)
            .max_by_key(|(_, out, _)| out.middle().x)
            .expect("such a way");
        let place = town.buildings.iter().find(|b| b.link(way.id).is_some());
        let place = place.expect("its building").place;
        let world = |p: Vec3| place.point(p).unwrap();
        let away = |s: &i64, e: &End| match e.floor == ground {
            true => dist(off(e, *s, 0, 2 * S), world(inn.middle())),
            false => dist(world(off(e, *s, 0, 2 * S)), out.middle()),
        };
        let so = [1, -1].into_iter().max_by_key(|s| away(s, &out)).unwrap();
        let si = [1, -1].into_iter().max_by_key(|s| away(s, &inn)).unwrap();
        Place {
            town,
            way,
            out,
            inn,
            so,
            si,
        }
    }
    fn outside(&self, along: i64, far: i64) -> (Id, Vec3) {
        (self.out.floor, off(&self.out, self.so, along, far))
    }
    fn inside(&self, along: i64, far: i64) -> (Id, Vec3) {
        (self.inn.floor, off(&self.inn, self.si, along, far))
    }
}

/// A world of `town` going on from `now`, with everybody where they stand (`who`) or lie asleep (`beds`, with their turn,
/// thousandths of a degree).
struct World {
    b: Bodies,
    now: i64,
    ended: BTreeMap<Id, Result<(), String>>,
    /// What the world wrote of whoever makes way.
    aside: Vec<Effect>,
    /// The fastest anybody went in a tick, µm, on one floor.
    fastest: i64,
}

fn quat(turn: i64) -> Quat {
    Quat::from_yaw_mdeg(turn).unwrap()
}

impl World {
    fn new(town: Town, who: &[(u64, (Id, Vec3))], beds: &[(u64, (Id, Vec3), i64)]) -> World {
        let mut b = Bodies::new(town, TICK).unwrap();
        let mut add = |n: u64, (node, at): (Id, Vec3), turn: i64| {
            let frame = Frame { node, slot: None };
            let body = b.town.surfaces[&node].place(id(n), frame, at, quat(turn));
            let body = body.unwrap_or_else(|e| panic!("{n}: {}: {}", e.name, e.detail));
            b.add_body(common::humanoid(), body).unwrap();
        };
        who.iter().for_each(|&(n, at)| add(n, at, 0));
        beds.iter().for_each(|&(n, at, turn)| add(n, at, turn));
        let now = 100 * S;
        b.begin(now);
        let mut placed = b.placed();
        for (n, ..) in beds {
            placed.get_mut(&id(*n)).unwrap().1 = Some(Stance::Lie);
        }
        b.wind_resume(&[] as &[Effect], |_| None, &placed, now, now, &BTreeMap::new());
        World {
            b,
            now,
            ended: BTreeMap::new(),
            aside: Vec::new(),
            fastest: 0,
        }
    }

    fn walk(&mut self, order: u64, who: u64, (node, to): (Id, Vec3)) {
        let ask = Ask::Walk {
            node,
            point: Some(to),
            gait: None,
        };
        let asked = Asked {
            body: id(who),
            actor: Actor::Soul(id(who)),
            ask,
            fallbacks: Vec::new(),
        };
        let started = self.b.start(vec![(id(order), asked)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    }

    fn at(&self, who: u64) -> (Id, Vec3) {
        self.b.pose(id(who)).unwrap()
    }

    fn tick(&mut self) {
        let before = self.b.poses();
        self.now += TICK;
        self.ended.extend(self.b.step(self.now));
        for (who, p) in before {
            let (node, at) = self.b.pose(who).unwrap();
            if node == p.frame.node {
                self.fastest = self.fastest.max(dist(at, p.position));
            }
        }
        let named = |e: &Effect| {
            let events = e.events.iter().flatten();
            events.map(|v| v.name.as_str().to_owned()).collect::<Vec<_>>()
        };
        let log = std::mem::take(&mut self.b.wind_log);
        let aside = |e: &Effect| named(e).iter().any(|n| n == "souls:step-aside");
        self.aside.extend(log.into_iter().filter(aside));
    }

    /// Ticks until `done` or for `most` µs; how long, or `None`.
    fn until(&mut self, most: i64, done: impl Fn(&World) -> bool) -> Option<i64> {
        let since = self.now;
        while self.now - since < most {
            if done(self) {
                return Some(self.now - since);
            }
            self.tick();
        }
        done(self).then_some(self.now - since)
    }

    fn lies(&self, who: u64) -> bool {
        self.b.placed()[&id(who)].1 == Some(Stance::Lie)
    }

    fn state(&self, who: u64) -> State {
        *self.b.wind.state(id(who)).unwrap()
    }

    fn why(&self, order: u64) -> String {
        let said = self.b.no_spot.get(&id(order));
        said.map_or(String::new(), |r| format!("{}: {}", r.name, r.detail))
    }

    /// Who made way, for whom and before which way, as the world wrote it.
    fn made_way(&self) -> Vec<(Id, Id, Id)> {
        let read = |v: &Value| replica::effects::read_id(v).unwrap();
        (self.aside.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|v| v.fields.contains_key(&7))
            .map(|v| (read(&v.fields[&3]), read(&v.fields[&1]), read(&v.fields[&7])))
            .collect()
    }
}

/// The places with one way: a house's door 0.9 m wide, and a floor whose front step is 1.2 m wide.
fn places() -> [Place; 2] {
    [
        Place::of(common::town(b"souls/sleeper-makes-way/1").0, 900_000),
        Place::of(deck(&[(240, 0, 3_000), (120, 3_000, 8_000)], 1_200), 1_200_000),
    ]
}

const BEFORE: [i64; 5] = [0, 250_000, 450_000, 600_000, 900_000];

/// Whoever is inside gets out, and whoever is outside gets in, wherever before the way somebody sleeps and whichever way
/// round they lie: outside before it, or inside.
#[test]
fn i11528_whoever_sleeps_before_the_only_way_makes_way() {
    let mut bad = Vec::new();
    let (mut slowest, mut moved, mut nearest) = (0, 0, i64::MAX);
    for p in places() {
        for (far, turn, outward, sleeps_out) in BEFORE.iter().flat_map(|&far| {
            [0, 90_000].into_iter().flat_map(move |turn| {
                [(true, true), (false, true), (true, false), (false, false)]
                    .map(|(outward, out)| (far, turn, outward, out))
            })
        }) {
            let bed = if sleeps_out { p.outside(0, far) } else { p.inside(0, far) };
            let (from, to) = match outward {
                true => (p.inside(0, 2_300_000), p.outside(0, 4 * S)),
                false => (p.outside(0, 4 * S), p.inside(0, 2_300_000)),
            };
            let mut w = World::new(
                p.town.copy().unwrap(),
                &[(WALKER, from)],
                &[(SLEEPER, bed, turn)],
            );
            let said = format!(
                "{} wide, asleep {far} {} turned {turn}, {}",
                p.way.width,
                if sleeps_out { "outside" } else { "inside" },
                if outward { "out" } else { "in" },
            );
            assert!(w.lies(SLEEPER), "{said}: lies");
            let slept = w.state(SLEEPER);
            w.walk(1, WALKER, to);
            let mut least = i64::MAX;
            let most = w.now + 40 * S;
            let since = w.now;
            while w.now < most && !w.ended.contains_key(&id(1)) {
                w.tick();
                let (a, b) = (w.at(WALKER), w.at(SLEEPER));
                if a.0 == b.0 {
                    least = least.min(dist(a.1, b.1));
                }
            }
            let took = w.now - since;
            // The sleeper comes to lie again, if it is still on its way.
            let down = w.until(10 * S, |w| w.lies(SLEEPER));
            let made = w.made_way();
            println!(
                "#11528 {said}: {:?} {} after {took}, asked {}, nearest {least}, fastest {}",
                w.ended.get(&id(1)),
                w.why(1),
                made.len(),
                w.fastest,
            );
            (slowest, nearest) = (slowest.max(took), nearest.min(least));
            moved += made.len();
            let now = w.state(SLEEPER);
            let still = w.at(SLEEPER) == bed;
            let right = w.ended.get(&id(1)) == Some(&Ok(()))
                && down.is_some()
                && w.b.wind.word(id(SLEEPER)) == Some(Word::Asleep)
                && (now.last, now.wander, now.zombie) == (slept.last, slept.wander, slept.zombie)
                && made.iter().all(|m| *m == (id(SLEEPER), id(WALKER), p.way.id))
                && (made.len() == 1 || (made.is_empty() && still))
                && w.fastest <= 150_000;
            if !right {
                bad.push(format!("{said}: {:?} {} after {took}, {made:?}", w.ended.get(&id(1)), w.why(1)));
            }
        }
    }
    println!("#11528 the slowest {slowest}, {moved} made way, nearest {nearest}");
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
    assert!(moved > 20, "{moved}");
}

/// Two who sleep side by side before one way both go, or as many as it takes; and two who want through at once have it done
/// for them once.
#[test]
fn i11528_two_asleep_side_by_side_and_two_who_want_out() {
    for p in places() {
        let beds = [
            (SLEEPER, p.outside(-320_000, 450_000), 0),
            (SLEEPER + 1, p.outside(320_000, 450_000), 0),
        ];
        let who = [
            (WALKER, p.inside(0, 900_000)),
            (WALKER + 1, p.inside(0, 1_900_000)),
        ];
        let mut w = World::new(p.town.copy().unwrap(), &who, &beds);
        w.walk(1, WALKER, p.outside(-600_000, 4 * S));
        w.walk(2, WALKER + 1, p.outside(600_000, 4 * S));
        let took = w.until(40 * S, |w| w.ended.len() == 2);
        println!(
            "#11528 two of each, {} wide: {took:?} {:?} {} {}, made way {:?}",
            p.way.width,
            w.ended,
            w.why(1),
            w.why(2),
            w.made_way()
        );
        assert!(w.ended.values().all(Result::is_ok) && w.ended.len() == 2);
        assert!(w.until(10 * S, |w| w.lies(SLEEPER) && w.lies(SLEEPER + 1)).is_some());
        let mut went: Vec<Id> = w.made_way().iter().map(|m| m.0).collect();
        let asked = went.len();
        went.sort();
        went.dedup();
        assert_eq!(went.len(), asked, "nobody goes twice");
        assert!((1..=2).contains(&asked), "{asked}");
    }
}

/// The sleeper's agent is back while the world walks its body aside: it has its body at once, awake and on its feet, and
/// the walk goes on past it as past anybody.
#[test]
fn i11528_an_agent_back_in_the_middle_has_its_body() {
    for p in places() {
        let bed = (SLEEPER, p.outside(0, 450_000), 0);
        let who = [(WALKER, p.inside(0, 900_000))];
        let mut w = World::new(p.town.copy().unwrap(), &who, &[bed]);
        w.walk(1, WALKER, p.outside(0, 5 * S));
        let up = w.until(20 * S, |w| !w.lies(SLEEPER) && dist(w.at(SLEEPER).1, bed.1.1) > 300_000);
        assert!(up.is_some(), "on its way: {}", w.why(1));
        w.b.agent_acted(id(SLEEPER), w.now);
        w.walk(2, SLEEPER, p.outside(2_500_000, 3 * S));
        let took = w.until(30 * S, |w| w.ended.len() == 2);
        println!("#11528 back in the middle, {} wide: {took:?} {:?}", p.way.width, w.ended);
        assert!(w.ended.values().all(Result::is_ok) && w.ended.len() == 2, "{:?}", w.ended);
        w.until(5 * S, |_| false);
        assert!(!w.lies(SLEEPER), "awake, it stays up");
        assert_eq!(w.b.wind.word(id(SLEEPER)), Some(Word::Awake));
        assert_eq!(w.made_way().len(), 1);
    }
}

/// The world starts again while the sleeper is on its way: it lies asleep where it was then, and the next who want through
/// have it make way again.
#[test]
fn i11528_a_restart_in_the_middle_leaves_it_asleep_and_the_way_free() {
    for p in places() {
        let bed = (SLEEPER, p.outside(0, 250_000), 0);
        let who = [(WALKER, p.inside(0, 900_000))];
        let mut w = World::new(p.town.copy().unwrap(), &who, &[bed]);
        w.walk(1, WALKER, p.outside(0, 5 * S));
        let up = w.until(20 * S, |w| !w.lies(SLEEPER) && dist(w.at(SLEEPER).1, bed.1.1) > 200_000);
        assert!(up.is_some(), "on its way: {}", w.why(1));
        // As a restart has it: every body where the log had it, the rule's state from its records.
        let (placed, carried) = (w.b.placed(), w.b.wind.carried());
        let slept = w.state(SLEEPER);
        let mut b = Bodies::new(p.town.copy().unwrap(), TICK).unwrap();
        for (body, (pose, _)) in &placed {
            let node = pose.frame.node;
            let at = b.town.surfaces[&node]
                .place(*body, pose.frame, pose.position, pose.orientation)
                .unwrap();
            b.add_body_at(common::humanoid(), at, &placed).unwrap();
        }
        let now = w.now + 5 * S;
        b.begin(now);
        b.wind_resume(&carried, |_| None, &placed, now, now, &BTreeMap::new());
        w = World {
            b,
            now,
            ended: BTreeMap::new(),
            aside: Vec::new(),
            fastest: 0,
        };
        w.tick();
        assert!(w.lies(SLEEPER), "asleep where it was");
        assert_eq!(w.state(SLEEPER).zombie, slept.zombie);
        w.walk(3, WALKER, p.outside(0, 5 * S));
        let took = w.until(40 * S, |w| !w.ended.is_empty());
        println!("#11528 after a restart, {} wide: {took:?} {:?}", p.way.width, w.ended);
        assert_eq!(w.ended.get(&id(3)), Some(&Ok(())), "{}", w.why(3));
        assert!(w.until(10 * S, |w| w.lies(SLEEPER)).is_some());
    }
}

/// On a landing with no other place to lie the sleeper stays, and so does one who is no more than lying there awake: the
/// walk ends within 5 s of coming to a stop, and says who is in the way.
#[test]
fn i11528_nowhere_else_to_lie_or_awake_and_the_walk_says_who_is_there() {
    // A floor, a landing 1.2 m square, and the ground.
    let p = Place::of(
        deck(&[(240, 0, 3_000), (120, 3_000, 4_200)], 1_200),
        1_200_000,
    );
    let top = Vec3::new(1_500_000, p.inn.middle().y, 0);
    let bed = (p.inn.floor, Vec3::new(3_600_000, p.inn.middle().y, 0));
    let mut w = World::new(p.town.copy().unwrap(), &[(WALKER, (p.inn.floor, top))], &[(SLEEPER, bed, 0)]);
    w.walk(1, WALKER, p.outside(0, 3 * S));
    let took = w.until(30 * S, |w| !w.ended.is_empty()).unwrap();
    println!("#11528 a narrow landing: {took} {:?} {}", w.ended, w.why(1));
    assert_eq!(w.ended[&id(1)], Err("goal-unreachable".into()));
    assert!(took < 7 * S, "{took}");
    assert!(w.made_way().is_empty() && w.at(SLEEPER) == bed && w.lies(SLEEPER));
    assert!(w.b.wind.word(id(SLEEPER)) == Some(Word::Asleep));
}

/// With a second way out the walk takes that one, and nobody is woken for it.
#[test]
fn i11528_with_a_second_way_nobody_is_moved() {
    let pieces = [(120, 0, 3_000), (240, 3_000, 5_000), (120, 5_000, 8_000)];
    let p = Place::of(deck(&pieces, 1_200), 1_200_000);
    let bed = (SLEEPER, p.outside(0, 250_000), 0);
    let from = (p.inn.floor, Vec3::new(6_500_000, p.inn.middle().y, 0));
    let mut w = World::new(p.town.copy().unwrap(), &[(WALKER, from)], &[bed]);
    w.walk(1, WALKER, p.outside(0, 3 * S));
    let took = w.until(60 * S, |w| !w.ended.is_empty());
    println!("#11528 a second way: {took:?} {:?} {}", w.ended, w.why(1));
    assert_eq!(w.ended.get(&id(1)), Some(&Ok(())), "{}", w.why(1));
    assert!(w.made_way().is_empty() && w.at(SLEEPER) == bed.1);
}
