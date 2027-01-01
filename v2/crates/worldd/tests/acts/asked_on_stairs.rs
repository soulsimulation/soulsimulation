//! An order to walk that comes while the world carries the Soul over a staircase is never refused for where it is just
//! then: its way is planned from the floor it lands on. Before, one to the place it was already going to was planned from
//! the middle of the stairs, on no floor, and refused.

use super::doorway_room::{Way, way};
use super::*;
use replica::kinds::sizes::{Build, Size};
use sim::unstick::Unstick;
use worldd::bodies::{Ask, Asked};

const TICK: i64 = 50_000;
/// The longest one walk here may take, µs.
const LONG: i64 = 60_000_000;
/// No body moves further than this in a tick, µm: a walk's 1.4 m/s is 70 mm.
const MOST: i64 = 120_000;
/// What a way over the stairs grows by when it ends at another spot, in millionths of it.
const SPOT: u32 = 50_000;

/// The Souls of the test world's staircase, walking between its two floors.
struct Stairs {
    b: Bodies,
    way: Way,
    ground: Id,
    /// The last order given.
    order: u64,
    /// Each body's place in the world and how far over the link it was, at the last tick.
    was: BTreeMap<Id, (Vec3, Option<(Id, u32)>)>,
}

impl Stairs {
    fn new(who: &[(Id, Size, usize)]) -> Stairs {
        Stairs::among(who, 0)
    }

    /// The same with so many small things in the world.
    fn among(who: &[(Id, Size, usize)], things: usize) -> Stairs {
        let text = testworld::generate(1, things).expect("the test world").text;
        let (mut town, nodes) = town_from(&text);
        town.prepare_classes([Size::Small, Size::Standard, Size::Medium])
            .expect("the ground of each size");
        let floors = ["building/floor-0", "building/floor-1"].map(|n| nodes[n]);
        let way = way(&town, sim::links::Kind::Stairs, floors, [1_500, 1_500]);
        let placed: Vec<_> = (who.iter())
            .map(|&(who, size, side)| {
                let frame = Frame {
                    node: way.nodes[side],
                    slot: None,
                };
                let floor = &town.surfaces_for(size).expect("its ground")[&way.nodes[side]];
                let (_, at) = floor.nearest(way.off[side]).expect("ground there");
                let body = floor.place(who, frame, at, Quat::IDENTITY);
                (size, body.expect("it stands"))
            })
            .collect();
        let mut b = Bodies::new(town, TICK).expect("the bodies");
        for (size, body) in placed {
            let build = Build {
                size,
                ..Build::STANDARD
            };
            b.add_body_built(humanoid(), body, build).expect("a body");
        }
        Stairs {
            b,
            way,
            ground: nodes["ground"],
            order: 1_000,
            was: BTreeMap::new(),
        }
    }

    /// `who` stands at the `side` end of the stairs itself, `aside` µm beside its middle.
    fn stands_at_end(&mut self, who: Id, side: usize, aside: i64) {
        let (node, end) = (self.way.nodes[side], self.way.ends[side]);
        let ground = self.b.town.surfaces_for(Size::Standard);
        let floor = &ground.expect("its ground")[&node];
        let near = floor.nearest(Vec3::new(end.x, end.y, end.z + aside));
        let (_, at) = near.expect("ground there");
        let body = floor.place(who, Frame { node, slot: None }, at, Quat::IDENTITY);
        let body = body.expect("it stands");
        let added = self.b.add_body_built(humanoid(), body, Build::STANDARD);
        added.expect("a body");
    }

    /// `who` has both hands full, as the world says it before each tick.
    fn hands_full(&mut self, who: Id) {
        self.b.runner.holders(BTreeSet::from([who]));
        let hands = self.b.runner.controller.climbing_hands(who);
        assert_eq!(hands.len(), 2, "two hands");
        let full = BTreeMap::from([(who, hands.into_iter().collect())]);
        self.b.runner.controller.set_full_hands(full);
    }

    /// `who` is sent to the point off the `side` end of the stairs, `aside` µm beside it.
    fn send(&mut self, who: Id, side: usize, aside: i64) -> Id {
        self.order += 1;
        let to = self.way.off[side];
        let ask = Ask::Walk {
            node: self.way.nodes[side],
            point: Some(Vec3::new(to.x, to.y, to.z + aside)),
            gait: None,
        };
        let begun = self.b.start(vec![(
            id(self.order),
            Asked {
                body: who,
                actor: Actor::Soul(who),
                ask,
                fallbacks: Vec::new(),
            },
        )]);
        for (order, how) in begun {
            assert!(order != id(self.order) || how.is_ok(), "begun: {how:?}");
        }
        id(self.order)
    }

    /// One tick, in which nobody jumps and nobody on the stairs is set back; the orders it ended.
    fn tick(&mut self) -> Vec<(Id, Result<(), String>)> {
        let ended = self.b.step(self.b.runner.now + TICK);
        self.b.start(Vec::new());
        let c = &self.b.runner.controller;
        for who in c.ids().collect::<Vec<_>>() {
            let pose = c.body(who).expect("a body").pose;
            let at = (self.b.town)
                .seen_from(pose.frame.node, pose.position, self.ground)
                .expect("one world");
            let on = c.crossing(who);
            if let Some((p, before)) = self.was.insert(who, (at, on)) {
                let moved = [at.x - p.x, at.y - p.y, at.z - p.z].map(i128::from);
                let moved = moved.iter().map(|d| d * d).sum::<i128>().isqrt() as i64;
                assert!(moved <= MOST, "{who:?} jumped {} mm", moved / 1000);
                if let (Some(a), Some(b)) = (before, on) {
                    // At its end it may be given a free spot beside another's, a longer way by a little.
                    let back = a.1.saturating_sub(b.1);
                    assert!(a.0 != b.0 || back <= SPOT, "set back: {} {}", a.1, b.1);
                }
            }
        }
        ended.into_iter().collect()
    }

    fn until(&mut self, order: Id) -> Result<(), String> {
        let from = self.b.runner.now;
        while self.b.runner.now - from < LONG {
            if let Some((_, how)) = self.tick().into_iter().find(|(o, _)| *o == order) {
                return how;
            }
        }
        Err("no end".into())
    }

    fn on_stairs(&self, who: Id) -> bool {
        self.b.runner.controller.carrying(who).is_some()
    }
}

/// At every tick of the way over the stairs and a few before and after, up and down, three sizes of body are sent again:
/// to where they were going, to a place beside it, or back. Each order arrives.
#[test]
fn an_order_at_any_point_of_a_staircase_arrives() {
    let who = id(100);
    let (mut asked, mut refused) = (0, Vec::new());
    for size in [Size::Small, Size::Standard, Size::Medium] {
        let mut s = Stairs::new(&[(who, size, 0)]);
        for from in [0, 1] {
            let to = 1 - from;
            let first = s.send(who, from, 0);
            assert_eq!(s.until(first), Ok(()), "{size:?} to its first end, {from}");
            // The ticks of a walk left alone in which it is on the stairs.
            let first = s.send(who, to, 0);
            let (mut n, mut on) = (0usize, Vec::new());
            let how = loop {
                if let Some((_, how)) = s.tick().into_iter().find(|(o, _)| *o == first) {
                    break how;
                }
                n += 1;
                if s.on_stairs(who) {
                    on.push(n);
                }
            };
            assert_eq!(how, Ok(()), "{size:?} over the stairs from {from}");
            assert!(on.len() > 20, "{size:?} from {from} was on them at {on:?}");
            let (start, end) = (on[0] - 3, on[on.len() - 1] + 3);
            let back = s.send(who, from, 0);
            assert_eq!(s.until(back), Ok(()), "{size:?} back to {from}");
            // The standard body at every tick, the others at every third.
            let every = if size == Size::Standard { 1 } else { 3 };
            for at in (start..=end).step_by(every) {
                for (side, aside) in [(to, 0), (to, 600_000), (from, 0)] {
                    s.send(who, to, 0);
                    for _ in 0..at {
                        s.tick();
                    }
                    let again = s.send(who, side, aside);
                    asked += 1;
                    if let Err(e) = s.until(again) {
                        refused.push(format!("{size:?} from {from} at tick {at}: to {side}: {e}"));
                    }
                    let back = s.send(who, from, 0);
                    assert_eq!(s.until(back), Ok(()), "{size:?} back to {from}");
                }
            }
        }
    }
    println!("{asked} orders on the stairs, {} refused", refused.len());
    refused.iter().for_each(|r| println!("  {r}"));
    assert!(refused.is_empty(), "{} of {asked} refused", refused.len());
}

/// One with both hands full, sent again on the way up and on the way down, arrives as one with free hands does.
#[test]
fn one_that_carries_something_is_sent_again_on_a_staircase() {
    let who = id(100);
    let (mut asked, mut refused) = (0, Vec::new());
    let mut s = Stairs::new(&[(who, Size::Standard, 0)]);
    s.hands_full(who);
    for from in [0, 1] {
        for wait in (0..60).step_by(5) {
            for (side, aside) in [(1 - from, 0), (1 - from, 600_000), (from, 0)] {
                let start = s.send(who, from, 0);
                assert_eq!(s.until(start), Ok(()), "to its first end, {from}");
                s.send(who, 1 - from, 0);
                while !s.on_stairs(who) {
                    s.tick();
                }
                for _ in 0..wait {
                    s.tick();
                }
                asked += usize::from(s.on_stairs(who));
                let again = s.send(who, side, aside);
                if let Err(e) = s.until(again) {
                    refused.push(format!("from {from} after {wait} ticks: to {side}: {e}"));
                }
            }
        }
    }
    println!("{asked} orders on the stairs, {} refused", refused.len());
    assert!(refused.is_empty(), "{refused:#?}");
    assert!(asked > 50, "{asked} on the stairs");
}

/// Where others stand at the end of the stairs, one waits on them to land. Sent again in that wait, up or down, it is
/// not refused for where it is, and it lands.
#[test]
fn one_waiting_to_land_is_sent_again() {
    let (who, others) = (id(100), [id(101), id(102), id(103)]);
    let mut waited = 0;
    for from in [0, 1] {
        for wait in [0, 5, 15, 30] {
            for (side, aside) in [(1 - from, 0), (1 - from, 600_000), (from, 0)] {
                let mut s = Stairs::new(&[(who, Size::Standard, from)]);
                s.send(who, 1 - from, 0);
                // They come to its end once it is on the stairs: before, it would not have set out.
                while s.was.get(&who).is_none_or(|(_, on)| on.is_none()) {
                    s.tick();
                }
                for (k, other) in others.into_iter().enumerate() {
                    s.stands_at_end(other, 1 - from, (k as i64 - 1) * 600_000);
                }
                s.b.runner.holders(others.into());
                // On the stairs and no further than a tick ago: it waits.
                let mut last = None;
                for _ in 0..LONG / TICK {
                    s.tick();
                    let (at, on) = s.was[&who];
                    if on.is_some() && last == Some(at) {
                        break;
                    }
                    last = Some(at);
                }
                for _ in 0..wait {
                    s.tick();
                }
                let on = s.on_stairs(who);
                waited += usize::from(on);
                let again = s.send(who, side, aside);
                let how = s.until(again);
                println!("from {from}, {wait} ticks on ({on}), to {side} {aside}: {how:?}");
                let why = how.err().unwrap_or_default();
                let where_it_is = why.contains("off-ground") || why.contains("no-way");
                assert!(!where_it_is, "{why}");
                assert!(!s.on_stairs(who), "it landed");
            }
        }
    }
    assert!(waited >= 12, "{waited} sent while it waited to land");
}

/// Two go over the stairs from both ends, each sent again and again to where it is going: both arrive, and no order is
/// refused on the way.
#[test]
fn two_sent_again_and_again_on_a_staircase_both_arrive() {
    let (a, b) = (id(100), id(101));
    for every in [1, 2, 5, 13] {
        let mut s = Stairs::new(&[(a, Size::Standard, 0), (b, Size::Medium, 1)]);
        let (mut up, mut down) = (s.send(a, 1, 600_000), s.send(b, 0, 600_000));
        let (mut n, mut ended) = (0, Vec::new());
        let (mut done, mut orders) = ([false; 2], 2);
        while done != [true; 2] && n < LONG / TICK {
            n += 1;
            for (o, how) in s.tick() {
                done[0] |= o == up && how.is_ok();
                done[1] |= o == down && how.is_ok();
                ended.push(how);
            }
            if n % every == 0 {
                if !done[0] && s.on_stairs(a) {
                    up = s.send(a, 1, 600_000);
                    orders += 1;
                }
                if !done[1] && s.on_stairs(b) {
                    down = s.send(b, 0, 600_000);
                    orders += 1;
                }
            }
        }
        let refused: Vec<_> = (ended.iter().filter_map(|e| e.as_ref().err()))
            .filter(|e| e.contains("off-ground") || e.contains("no-way"))
            .collect();
        println!(
            "sent again every {every} ticks: {orders} orders, {} refused",
            refused.len()
        );
        assert!(refused.is_empty(), "every {every}: {refused:?}");
        assert_eq!(
            done, [true; 2],
            "both arrive, sent again every {every} ticks"
        );
    }
}

/// One sent again on the stairs and then stopped walks no further than the floor it lands on, and its next order is
/// carried out.
#[test]
fn one_stopped_on_a_staircase_lands_and_stays() {
    let who = id(100);
    for wait in [1, 6, 20] {
        let mut s = Stairs::new(&[(who, Size::Standard, 0)]);
        s.send(who, 1, 0);
        while !s.on_stairs(who) {
            s.tick();
        }
        for _ in 0..wait {
            s.tick();
        }
        let again = s.send(who, 1, 0);
        s.tick();
        assert!(s.b.cancel(again).is_some(), "its walk was going on");
        for _ in 0..200 {
            s.tick();
        }
        assert!(!s.on_stairs(who), "it landed");
        let stood = s.was[&who].0;
        for _ in 0..40 {
            s.tick();
        }
        assert_eq!(s.was[&who].0, stood, "stopped, it stays where it landed");
        let next = s.send(who, 0, 0);
        assert_eq!(
            s.until(next),
            Ok(()),
            "stopped {wait} ticks up, then sent back"
        );
    }
}

/// How long an order given on the stairs takes to arrive and what its ticks cost, in a small world and a large one.
#[test]
#[ignore = "a measurement, by hand and in a release build: cargo test --release … -- --ignored measures_orders_on"]
#[allow(clippy::disallowed_methods)]
fn measures_orders_on_a_staircase() {
    let who = id(100);
    for things in [0, 10_000] {
        let mut s = Stairs::among(&[(who, Size::Standard, 0)], things);
        // Where it was at every tick, in one number: the same on every machine.
        let mut print = 0xcbf2_9ce4_8422_2325_u64;
        let (mut took, mut cost) = (BTreeMap::<&str, Vec<String>>::new(), Vec::new());
        for at in (0..60).step_by(4) {
            let orders = [("same", 1, 0), ("beside", 1, 600_000), ("back", 0, 0)];
            for (name, side, aside) in orders {
                s.send(who, 1, 0);
                while !s.on_stairs(who) {
                    s.tick();
                }
                for _ in 0..at {
                    s.tick();
                }
                let (order, mut n) = (s.send(who, side, aside), 0);
                let how = loop {
                    let from = std::time::Instant::now();
                    let ended = s.tick();
                    cost.push(from.elapsed().as_micros());
                    n += 1;
                    let p = s.was[&who].0;
                    for v in [p.x, p.y, p.z] {
                        print = (print ^ v as u64).wrapping_mul(0x0100_0000_01b3);
                    }
                    if let Some((_, how)) = ended.into_iter().find(|(o, _)| *o == order) {
                        break how;
                    }
                };
                let said = how.map_or_else(|e| e, |()| n.to_string());
                took.entry(name).or_default().push(said);
                let back = s.send(who, 0, 0);
                let _ = s.until(back);
            }
        }
        cost.sort_unstable();
        let (half, most) = (cost[cost.len() / 2], cost[cost.len() * 99 / 100]);
        println!(
            "{things} things: a tick {half} µs, 99 of 100 under {most} µs; walks {print:016x}"
        );
        for (name, n) in took {
            println!("  {name}: ticks to arrive {}", n.join(" "));
        }
    }
}
