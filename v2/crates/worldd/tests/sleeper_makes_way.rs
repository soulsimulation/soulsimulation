//! #11528: whoever fell asleep on the floor before the only way out of somewhere, or into it, shuts nobody in: once
//! somebody wants through, the world walks the sleeper aside in their sleep, and they lie down again, asleep since when
//! they were. Never one who is awake, nor when there is another way or nowhere to lie.
//! `cargo test -p worldd --test sleeper_makes_way`.

#[path = "../../sim/tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;

use common::yard::{Thing, Way, yard};
use common::{Piece, id, land, town_of};
use replica::effects::{Actor, Effect};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::{Frame, Quat, Vec3};
use sim::controller::Stance;
use sim::links::{End, Kind, Link};
use sim::slots::worked::Worked;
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
    let at =
        |n: i64, d: i64| i64::try_from(i128::from(n) * i128::from(d) / i128::from(len)).unwrap();
    Vec3::new(
        m.x + at(dx, along) - s * at(dz, out),
        m.y,
        m.z + at(dz, along) + s * at(dx, out),
    )
}

/// A hall 6 m square whose ways in and out are `doors` ([`common::hall`]), and the last of them.
fn hall(doors: &[(i64, i64)]) -> Place {
    let im = import_eden::load(&common::hall(doors)).expect("loads");
    let wide = doors[doors.len() - 1].1 * 1_000;
    Place::of(town_of(im, b"souls/sleeper-makes-way/1").0, wide)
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
    ended_at: BTreeMap<Id, i64>,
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
        b.wind_resume(
            &[] as &[Effect],
            |_| None,
            &placed,
            now,
            now,
            &BTreeMap::new(),
        );
        World {
            b,
            now,
            ended: BTreeMap::new(),
            ended_at: BTreeMap::new(),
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
        let mut ended = self.b.step(self.now);
        // The walks asked for here; the world's own, of whoever makes way, end as well.
        ended.retain(|(order, _)| (1..=3).any(|n| *order == id(n)));
        self.ended_at
            .extend(ended.iter().map(|(order, _)| (*order, self.now)));
        self.ended.extend(ended);
        for (who, p) in before {
            let (node, at) = self.b.pose(who).unwrap();
            if node == p.frame.node {
                self.fastest = self.fastest.max(dist(at, p.position));
            }
        }
        let named = |e: &Effect| {
            let events = e.events.iter().flatten();
            events
                .map(|v| v.name.as_str().to_owned())
                .collect::<Vec<_>>()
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
            .map(|v| {
                (
                    read(&v.fields[&3]),
                    read(&v.fields[&1]),
                    read(&v.fields[&7]),
                )
            })
            .collect()
    }
}

/// The places with one way: doors 0.9 and 1.2 m wide.
fn places() -> [Place; 2] {
    [hall(&[(0, 900)]), hall(&[(0, 1_200)])]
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
            let bed = if sleeps_out {
                p.outside(0, far)
            } else {
                p.inside(0, far)
            };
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
                && made
                    .iter()
                    .all(|m| *m == (id(SLEEPER), id(WALKER), p.way.id))
                && (made.len() == 1 || (made.is_empty() && still))
                && w.fastest <= 150_000;
            if !right {
                bad.push(format!(
                    "{said}: {:?} {} after {took}, {made:?}",
                    w.ended.get(&id(1)),
                    w.why(1)
                ));
            }
        }
    }
    println!("#11528 the slowest {slowest}, {moved} made way, nearest {nearest}");
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
    assert!(moved > 20, "{moved}");
}

/// At a ladder's foot, the only way onto a loft and off it, somebody sleeps: whoever is up gets down, whoever is below gets
/// up, and the sleeper makes way at most once. The ladder is climbed straight up against the loft's edge.
#[test]
fn i11528_at_the_foot_of_the_only_ladder() {
    let ladder = Way {
        name: "ladder",
        kind: "ladder",
        levels: [0, 1],
        path: vec![[-300, 0], [-300, 0], [0, 0]],
        width: 600,
        y: [0, 3_000],
    };
    let loft = Thing {
        name: "loft",
        floors: vec![(1, 3_000, [0, 4_000], [-1_500, 1_500])],
        ways: vec![ladder],
        solids: vec!["[2000, 0, 2000, 1500, 0, 2981, 3000]"],
        ..Thing::default()
    };
    let town = town_of(yard(&[loft]), b"souls/sleeper-makes-way/3").0;
    let ground = town.ground;
    let links = town.buildings.iter().flat_map(|b| &b.links);
    let link = links
        .filter(|l| l.kind == Kind::Ladder && l.blocked.is_none())
        .max_by_key(|l| l.width)
        .expect("the ladder");
    let [Some(a), Some(b)] = link.ends else {
        panic!("{:?}", link.ends)
    };
    let (foot, top) = if a.floor == ground { (a, b) } else { (b, a) };
    assert!(foot.floor == ground && top.floor != ground);
    let (way, foot) = (link.id, foot.middle());
    // The loft lies to larger x from its ladder.
    let below = |far: i64| (ground, Vec3::new(foot.x - far, foot.y, foot.z));
    let above = (top.floor, {
        let m = top.middle();
        Vec3::new(m.x + 2 * S, m.y, m.z)
    });
    let (mut bad, mut moved) = (Vec::new(), 0);
    for (far, turn, down) in BEFORE.iter().flat_map(|&far| {
        [0, 90_000]
            .into_iter()
            .flat_map(move |turn| [true, false].map(|down| (far, turn, down)))
    }) {
        let (from, to) = match down {
            true => (above, below(4 * S)),
            false => (below(4 * S), above),
        };
        let bed = below(far);
        let mut w = World::new(
            town.copy().unwrap(),
            &[(WALKER, from)],
            &[(SLEEPER, bed, turn)],
        );
        w.walk(1, WALKER, to);
        let took = w.until(60 * S, |w| !w.ended.is_empty());
        let lies = w.until(10 * S, |w| w.lies(SLEEPER)).is_some();
        let made = w.made_way();
        let said = format!(
            "asleep {far} from a ladder's foot turned {turn}, {}: {:?} {} after {took:?}, {made:?}",
            if down { "down" } else { "up" },
            w.ended.get(&id(1)),
            w.why(1),
        );
        println!("#11528 {said}");
        moved += made.len();
        let right = w.ended.get(&id(1)) == Some(&Ok(()))
            && lies
            && w.b.wind.word(id(SLEEPER)) == Some(Word::Asleep)
            && made.len() <= 1
            && made.iter().all(|m| *m == (id(SLEEPER), id(WALKER), way))
            && (made.len() == 1 || w.at(SLEEPER) == bed);
        if !right {
            bad.push(said);
        }
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
    assert!(moved > 0, "nobody had to make way");
}

/// Two who sleep side by side before one way: as many go as it takes, each once, and two who want through at once have it
/// done for them once. A little farther off, whoever comes out squeezes through between the two, by the ladder's own rung.
#[test]
fn i11528_two_asleep_side_by_side_and_two_who_want_out() {
    for (p, far) in places()
        .iter()
        .flat_map(|p| [50_000, 250_000, 450_000].map(|far| (p, far)))
    {
        let beds = [
            (SLEEPER, p.outside(-320_000, far), 90_000),
            (SLEEPER + 1, p.outside(320_000, far), 90_000),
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
            "#11528 two of each, {} wide, {far} off: {took:?} {:?} {} {}, made way {:?}",
            p.way.width,
            w.ended,
            w.why(1),
            w.why(2),
            w.made_way()
        );
        assert!(w.ended.values().all(Result::is_ok) && w.ended.len() == 2);
        assert!(
            w.until(10 * S, |w| w.lies(SLEEPER) && w.lies(SLEEPER + 1))
                .is_some()
        );
        let mut went: Vec<Id> = w.made_way().iter().map(|m| m.0).collect();
        let asked = went.len();
        went.sort();
        went.dedup();
        assert_eq!(went.len(), asked, "nobody goes twice");
        assert!(asked <= 2 && (asked > 0 || far > 50_000), "{asked}");
        assert!(took.is_some_and(|t| t < 30 * S), "{took:?}");
    }
}

/// The sleeper's agent is back while the world walks its body aside: it has its body at once, awake and on its feet, and
/// the walk goes on past it as past anybody.
#[test]
fn i11528_an_agent_back_in_the_middle_has_its_body() {
    for p in places() {
        let bed = (SLEEPER, p.outside(0, 250_000), 0);
        let who = [(WALKER, p.inside(0, 900_000))];
        let mut w = World::new(p.town.copy().unwrap(), &who, &[bed]);
        w.walk(1, WALKER, p.outside(0, 5 * S));
        let up = w.until(20 * S, |w| {
            !w.lies(SLEEPER) && dist(w.at(SLEEPER).1, bed.1.1) > 300_000
        });
        assert!(up.is_some(), "on its way: {}", w.why(1));
        w.b.agent_acted(id(SLEEPER), w.now);
        w.walk(2, SLEEPER, p.outside(2_500_000, 3 * S));
        let took = w.until(30 * S, |w| w.ended.len() == 2);
        println!(
            "#11528 back in the middle, {} wide: {took:?} {:?}",
            p.way.width, w.ended
        );
        assert!(
            w.ended.values().all(Result::is_ok) && w.ended.len() == 2,
            "{:?}",
            w.ended
        );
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
        let up = w.until(20 * S, |w| {
            !w.lies(SLEEPER) && dist(w.at(SLEEPER).1, bed.1.1) > 200_000
        });
        assert!(up.is_some(), "on its way: {}", w.why(1));
        // As a restart has it: every body where the log had it, the rule's state from its records.
        let (placed, carried) = (w.b.placed(), w.b.wind.carried());
        let slept = w.state(SLEEPER);
        let mut b = Bodies::new(p.town.copy().unwrap(), TICK).unwrap();
        for (body, (pose, _)) in &placed {
            let node = pose.frame.node;
            let (on, build) = (&b.town.surfaces[&node], Build::STANDARD);
            let (at, facing) = (pose.position, pose.orientation);
            let at = sim::slots::placed_off(on, *body, pose.frame, at, facing, build).unwrap();
            b.add_body_at(common::humanoid(), at, &placed).unwrap();
        }
        let now = w.now + 5 * S;
        b.begin(now);
        b.wind_resume(&carried, |_| None, &placed, now, now, &BTreeMap::new());
        w = World {
            b,
            now,
            ended: BTreeMap::new(),
            ended_at: BTreeMap::new(),
            aside: Vec::new(),
            fastest: 0,
        };
        w.tick();
        assert!(w.lies(SLEEPER), "asleep where it was");
        assert_eq!(w.state(SLEEPER).zombie, slept.zombie);
        w.walk(3, WALKER, p.outside(0, 5 * S));
        let took = w.until(40 * S, |w| !w.ended.is_empty());
        println!(
            "#11528 after a restart, {} wide: {took:?} {:?}",
            p.way.width, w.ended
        );
        assert_eq!(w.ended.get(&id(3)), Some(&Ok(())), "{}", w.why(3));
        assert!(w.until(10 * S, |w| w.lies(SLEEPER)).is_some());
    }
}

/// With nowhere to go to the sleeper stays, and so does one who only lies there awake: the walk ends within 5 s of coming to
/// a stop, and says who is in the way.
#[test]
fn i11528_nowhere_else_to_lie_or_awake_and_the_walk_says_who_is_there() {
    for p in places() {
        // Behind the sleeper and beside the hall the ground is full: others sleep there, body by body.
        let ring = (-11..=11)
            .flat_map(|i: i64| (-6..=12).map(move |j| (i * 600_000, 450_000 + j * 600_000)));
        let full: Vec<_> = (ring
            .filter(|&(along, far)| match far {
                450_000 => along != 0,
                _ => far > 450_000 || along.abs() >= 3_600_000,
            })
            .enumerate())
        .map(|(k, (along, far))| (SLEEPER + 1 + k as u64, p.outside(along, far), 0))
        .collect();
        for (others, awake) in [(full, false), (Vec::new(), true)] {
            let bed = p.outside(0, 250_000);
            let mut beds = vec![(SLEEPER, bed, 0)];
            beds.extend(others);
            let mut w = World::new(
                p.town.copy().unwrap(),
                &[(WALKER, p.inside(0, 2 * S))],
                &beds,
            );
            if awake {
                w.b.wind.acted(id(SLEEPER), w.now);
            }
            w.walk(1, WALKER, p.outside(0, 9 * S));
            let took = w.until(30 * S, |w| !w.ended.is_empty()).unwrap();
            println!(
                "#11528 nowhere to go, awake {awake}: {took} {:?} {}",
                w.ended,
                w.why(1)
            );
            assert_eq!(w.ended[&id(1)], Err("goal-unreachable".into()));
            assert!(took < 7 * S, "{took}");
            assert!(w.made_way().is_empty() && w.at(SLEEPER) == bed && w.lies(SLEEPER));
        }
    }
}

/// #11441: whoever makes way lies down on no ground others build on, for nobody moves them from there again: with such
/// ground round the place they would go to, they go to the next one off it.
#[test]
fn i11528_nobody_makes_way_onto_ground_that_is_built_on() {
    /// How far a sleeper lies from such ground at the least, µm (`KEPT_OFF`), less a walk's short end.
    const OFF: i64 = 1_500_000;
    for p in places() {
        let bed = p.outside(0, 250_000);
        let goes = |built_on: Option<(Id, Vec3)>| {
            let mut w = World::new(
                p.town.copy().unwrap(),
                &[(WALKER, p.inside(0, 2 * S))],
                &[(SLEEPER, bed, 0)],
            );
            if let Some((floor, at)) = built_on {
                let ground = Worked {
                    by: id(9_001),
                    floor,
                    ways: vec![([at, at], 0)],
                    up: Default::default(),
                    middle: [at.x, at.z],
                };
                w.b.work_on(vec![ground], w.now);
            }
            w.walk(1, WALKER, p.outside(0, 9 * S));
            w.until(40 * S, |w| !w.ended.is_empty() && w.lies(SLEEPER));
            assert_eq!(w.ended.get(&id(1)), Some(&Ok(())), "{}", w.why(1));
            assert_eq!(w.made_way().len(), 1);
            w.at(SLEEPER)
        };
        let nearest = goes(None);
        let next = goes(Some(nearest));
        let off = dist(nearest.1, next.1);
        println!("#11441 off ground that is built on: {nearest:?}, then {next:?}, {off} off");
        assert!(nearest.0 == next.0 && off >= OFF, "{off}");
    }
}

/// With a second way the walk takes that one, and nobody is moved for it: over a deck's other edges, and by the other of
/// two doors.
#[test]
fn i11528_with_a_second_way_nobody_is_moved() {
    let pieces = [(240, 0, 3_000), (120, 3_000, 8_000)];
    let of_deck = Place::of(deck(&pieces, 1_200), 1_200_000);
    for p in [of_deck, hall(&[(-1_500, 900), (1_500, 900)])] {
        let bed = (SLEEPER, p.outside(0, 250_000), 0);
        let mut w = World::new(
            p.town.copy().unwrap(),
            &[(WALKER, p.inside(0, 1_500_000))],
            &[bed],
        );
        w.walk(1, WALKER, p.outside(0, 3 * S));
        let took = w.until(60 * S, |w| !w.ended.is_empty());
        println!("#11528 a second way: {took:?} {:?} {}", w.ended, w.why(1));
        assert_eq!(w.ended.get(&id(1)), Some(&Ok(())), "{}", w.why(1));
        assert!(w.made_way().is_empty() && w.at(SLEEPER) == bed.1);
    }
}

/// Two doors side by side, somebody asleep before each, and two who want through, one out and one in: of the two who sleep
/// one goes, once, to where it lies before neither door, and both walks are through.
#[test]
fn i11528_two_doors_side_by_side_and_nobody_goes_to_and_fro() {
    let p = hall(&[(-800, 900), (800, 900)]);
    let doors: Vec<End> = (p.town.buildings.iter().flat_map(|b| &b.links))
        .filter_map(|l| {
            l.ends
                .into_iter()
                .flatten()
                .find(|e| e.floor == p.out.floor)
        })
        .collect();
    assert_eq!(doors.len(), 2);
    let before = |e: &End, far: i64| (e.floor, Vec3::new(e.middle().x, 0, e.middle().z + far));
    let beds = [
        (SLEEPER, before(&doors[0], 250_000), 0),
        (SLEEPER + 1, before(&doors[1], 250_000), 0),
    ];
    let (inside, outside) = (p.inside(-800_000, 2 * S), p.outside(-800_000, 4 * S));
    let mut w = World::new(
        p.town.copy().unwrap(),
        &[(WALKER, inside), (WALKER + 1, outside)],
        &beds,
    );
    w.walk(1, WALKER, p.outside(0, 5 * S));
    w.walk(2, WALKER + 1, p.inside(0, 2 * S));
    let took = w.until(60 * S, |w| w.ended.len() == 2);
    let made = w.made_way();
    println!(
        "#11528 two doors: {took:?} {:?} {} {}, made way {made:?}",
        w.ended,
        w.why(1),
        w.why(2)
    );
    assert!(w.ended.len() == 2 && w.ended.values().all(Result::is_ok));
    assert!(
        w.until(10 * S, |w| w.lies(SLEEPER) && w.lies(SLEEPER + 1))
            .is_some()
    );
    let mut went: Vec<Id> = made.iter().map(|m| m.0).collect();
    went.sort();
    went.dedup();
    assert!(
        went.len() == made.len() && !made.is_empty(),
        "nobody goes twice: {made:?}"
    );
    for who in went {
        let (_, at) = w.b.pose(who).unwrap();
        for e in &doors {
            assert!(
                sim::spots::to_segment(at, e.a, e.b) > 560_000,
                "before no door"
            );
        }
    }
}

/// With everything near taken the sleeper goes some metres, and the walk waits for it: its act is timed anew once the way
/// is free.
#[test]
fn i11528_a_place_far_off_is_waited_for() {
    for p in places() {
        // A lane straight out from the door is free, wide enough to walk and too narrow to lie down in. Beside the crowd
        // there is room, nearer than the lane's end, and only over others.
        let full = (-6..=6)
            .filter(|&i: &i64| i != 0)
            .flat_map(|i| (0..=6).map(move |j| (i * 640_000, 450_000 + j * 600_000)));
        let mut beds: Vec<_> = (full.enumerate())
            .map(|(k, (along, far))| (SLEEPER + 1 + k as u64, p.outside(along, far), 90_000))
            .collect();
        beds.push((SLEEPER, p.outside(0, 250_000), 0));
        let mut w = World::new(
            p.town.copy().unwrap(),
            &[(WALKER, p.inside(0, 2 * S))],
            &beds,
        );
        w.walk(1, WALKER, p.outside(0, 9 * S));
        let mut anew = Vec::new();
        for _ in 0..60 * S / TICK {
            w.tick();
            if w.b.runner.timed_anew(id(1)) {
                anew.push(w.now - 100 * S);
            }
        }
        let took = w.ended_at.get(&id(1)).map(|at| at - 100 * S);
        let far = dist(w.at(SLEEPER).1, p.outside(0, 250_000).1);
        println!(
            "#11528 a far place: {took:?} {:?} {}, {far} off, timed anew at {anew:?}",
            w.ended,
            w.why(1)
        );
        assert_eq!(w.ended.get(&id(1)), Some(&Ok(())), "{}", w.why(1));
        assert!(w.made_way().len() == 1 && far > 3 * S, "{far}");
        // As it was asked for, and as the way was free: what it waited for in between counts for nothing.
        assert!(anew.len() >= 2, "{anew:?}");
    }
}
