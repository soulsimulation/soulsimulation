//! Others come to stand across the end of a staircase while a Soul is on it. It waits on the last free step: those with
//! no reason to stay make room, and it goes on as soon as there is some. With none after the never-stuck ladder's wait
//! (`sim::unstick::END`) its order ends, says who stands there and what helps, and it goes back to where it began. An
//! order given anew in that wait ends the same: before, it ended without a word of who stood there. Its wait is the one
//! that began when the Soul came to stand, so nobody stands on a staircase for ever by asking again and again.

use super::doorway_room::{Way, way};
use super::*;
use replica::kinds::sizes::Size;
use worldd::bodies::{Ask, Asked};

const TICK: i64 = 50_000;
/// The longest one walk here may take, µs.
const LONG: i64 = 60_000_000;

/// Those who come to stand there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Others {
    /// With no reason to stay.
    Idle,
    /// By their own orders to stay.
    Stay,
    /// The same, for eight seconds: then they are gone.
    Leave,
}

fn who() -> Id {
    id(100)
}

const OTHERS: [u64; 3] = [101, 102, 103];

struct Stairs {
    b: Bodies,
    way: Way,
}

impl Stairs {
    fn new(from: usize) -> Stairs {
        let text = testworld::generate(1, 0).expect("the test world").text;
        let (town, nodes) = town_from(&text);
        let floors = ["building/floor-0", "building/floor-1"].map(|n| nodes[n]);
        let way = way(&town, sim::links::Kind::Stairs, floors, [1_500, 1_500]);
        let b = Bodies::new(town, TICK).expect("the bodies");
        let mut s = Stairs { b, way };
        s.stands(who(), from, s.way.off[from]);
        s
    }

    fn stands(&mut self, body: Id, side: usize, at: Vec3) {
        let node = self.way.nodes[side];
        let ground = self.b.town.surfaces_for(Size::Standard);
        let floor = &ground.expect("its ground")[&node];
        let (_, at) = floor.nearest(at).expect("ground there");
        let body = floor.place(body, Frame { node, slot: None }, at, Quat::IDENTITY);
        let body = body.expect("it stands");
        self.b.add_body(humanoid(), body).expect("a body");
    }

    /// It is sent to the point off the `side` end, `aside` µm beside it.
    fn send(&mut self, order: u64, side: usize, aside: i64) {
        let to = self.way.off[side];
        let ask = Ask::Walk {
            node: self.way.nodes[side],
            point: Some(Vec3::new(to.x, to.y, to.z + aside)),
            gait: None,
        };
        let asked = Asked {
            body: who(),
            actor: Actor::Soul(who()),
            ask,
            fallbacks: Vec::new(),
        };
        let begun = self.b.start(vec![(id(order), asked)]);
        let refused = (begun.iter()).any(|(o, r)| *o == id(order) && r.is_err());
        assert!(!refused, "{begun:?}");
    }

    /// Three stand across the `side` end.
    fn close(&mut self, side: usize, how: Others) {
        let end = self.way.ends[side];
        for (k, other) in OTHERS.into_iter().enumerate() {
            let aside = (k as i64 - 1) * 600_000;
            self.stands(id(other), side, Vec3::new(end.x, end.y, end.z + aside));
        }
        if how != Others::Idle {
            self.b.runner.staying.extend(OTHERS.map(id));
        }
    }

    fn tick(&mut self, world: &Replica) -> Vec<(Id, Result<(), String>)> {
        let now = self.b.runner.now + TICK;
        let alone = &mut sim::controller::Alone;
        let ended = self.b.step_jointly_in(world.tree(), now, alone);
        self.b.start(Vec::new());
        ended
    }

    fn height(&self) -> i64 {
        let b = self.b.runner.controller.body(who()).expect("a body");
        b.pose.position.y
    }
}

/// When an order is given anew while it waits: every so many ticks, to which side, how far beside the point, µm.
type Again = Option<(usize, usize, i64)>;

/// How the last order given ended, how long it had waited on the stairs by then, µs, and what it says.
fn ends(from: usize, how: Others, again: Again) -> (Result<(), String>, i64, String) {
    let world = world_of(zone_place(), built());
    let mut s = Stairs::new(from);
    s.send(1, 1 - from, 0);
    while !(1_000_000..2_000_000).contains(&s.height()) {
        s.tick(&world);
    }
    s.close(1 - from, how);
    let came = s.b.runner.now;
    let (mut order, mut stood) = (1, 0);
    while s.b.runner.now - came < LONG {
        if how == Others::Leave && s.b.runner.now - came == 8_000_000 {
            for other in OTHERS {
                assert!(s.b.runner.controller.remove(id(other)));
            }
        }
        let was = s.height();
        let ended = s.tick(&world);
        if s.b.runner.controller.carrying(who()).is_some() && s.height() == was {
            stood += 1;
        }
        if let Some((_, end)) = ended.into_iter().find(|(o, _)| *o == id(order)) {
            let said = s.b.no_spot.remove(&id(order)).map(|r| r.detail);
            // Whatever its end, it stands on a floor soon after.
            for _ in 0..200 {
                s.tick(&world);
            }
            let on = s.b.runner.controller.carrying(who());
            assert_eq!(on, None, "left on the stairs");
            return (end, stood * TICK, said.unwrap_or_default());
        }
        let held = s.b.runner.controller.held(who());
        if let Some((_, side, aside)) = again.filter(|a| held && stood % a.0 as i64 == 0) {
            order += 1;
            s.send(order, side, aside);
        }
    }
    panic!("no end: from {from}, {how:?}, {again:?}");
}

#[test]
fn one_held_at_the_blocked_end_of_a_staircase_goes_on_or_says_who_stands_there() {
    let mut wrong = Vec::new();
    for from in [0, 1] {
        for how in [Others::Idle, Others::Leave, Others::Stay] {
            let to = 1 - from;
            for again in [
                None,
                Some((200, to, 0)),
                Some((200, to, 400_000)),
                Some((40, to, 0)),
            ] {
                let (end, stood, said) = ends(from, how, again);
                let case = format!("from {from}, {how:?}, {again:?}: {end:?} {stood} µs, {said}");
                println!("{case}");
                // The ladder's wait, and the second by which it reads it.
                let wait = sim::unstick::END..=sim::unstick::END + sim::unstick::SECOND;
                let right = match how {
                    Others::Idle | Others::Leave => end.is_ok(),
                    Others::Stay => {
                        end == Err("goal-unreachable".into())
                            && wait.contains(&stood)
                            && said.contains(" in the way")
                            && said.contains("next: ask")
                    }
                };
                if !right {
                    wrong.push(case);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Sent to the other side in the middle of free stairs: till it lands, the ladder's goal is the floor it is carried to,
/// and after that the floor the newest order goes to. A build that waits for whoever comes down reads that goal.
#[test]
fn one_sent_back_in_the_middle_of_a_staircase_goes_where_the_newest_order_says() {
    for from in [0, 1] {
        let world = world_of(zone_place(), built());
        let mut s = Stairs::new(from);
        s.send(1, 1 - from, 0);
        while !(1_000_000..2_000_000).contains(&s.height()) {
            s.tick(&world);
        }
        s.send(2, from, 0);
        let (there, back) = (s.way.nodes[1 - from], s.way.nodes[from]);
        let mut ticks = 0;
        while s.b.runner.controller.carrying(who()).is_some() {
            let goes = s.b.unstuck.ladder.goes_to(who());
            assert_eq!(goes, Some(there), "from {from}, carried on");
            s.tick(&world);
            ticks += 1;
            assert!(ticks < 400, "it lands");
        }
        // Planned anew from the floor it stands on.
        while s.b.unstuck.ladder.order(who()) != Some(id(2)) {
            s.tick(&world);
            ticks += 1;
            assert!(ticks < 400, "it is planned");
        }
        let l = &s.b.unstuck.ladder;
        let now = (l.order(who()), l.goes_to(who()));
        assert_eq!(now, (Some(id(2)), Some(back)), "from {from}, landed");
    }
}

/// Those at the end sleep there: it is told so, after an order given anew too.
#[test]
fn one_held_by_who_sleeps_at_the_end_of_a_staircase_is_told_so() {
    for again in [false, true] {
        let world = world_of(zone_place(), built());
        let mut s = Stairs::new(0);
        s.send(1, 1, 0);
        while !(1_000_000..2_000_000).contains(&s.height()) {
            s.tick(&world);
        }
        s.close(1, Others::Idle);
        let now = s.b.runner.now;
        let mut placed = s.b.placed();
        placed.retain(|b, _| *b != who());
        for p in placed.values_mut() {
            p.1 = Some(sim::controller::Stance::Lie);
        }
        let none = &[] as &[Effect];
        s.b.wind_resume(none, |_| None, &placed, now, now, &BTreeMap::new());
        assert!(OTHERS.iter().all(|o| s.b.asleep(id(*o))), "they sleep");
        let mut order = 1;
        let end = (0..1_200).find_map(|k| {
            let ended = s.tick(&world);
            if again && order == 1 && s.b.runner.controller.held(who()) && k > 100 {
                order = 2;
                s.send(2, 1, 0);
            }
            let end = ended.into_iter().find(|(o, _)| *o == id(order));
            end.map(|(_, how)| (k, how))
        });
        let said = s.b.no_spot.get(&id(order)).map(|r| r.detail.clone());
        println!("asleep, again {again}: {end:?}, {said:?}");
        let (_, how) = end.expect("an end");
        assert_eq!(how, Err("goal-unreachable".into()));
        assert!(said.is_some_and(|t| t.contains("asleep in the way")));
    }
}
