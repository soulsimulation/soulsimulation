//! A generated follow, a walk and an unrelated body taking a seat
//! in one tick. Only the walk input is supplied here. The orders,
//! guards, hand-off to the controller and effects run as in the world.
use super::*;
use crate::controller::Joint;
use crate::host::{Followers, Run, Runner, Staged, hand_on_threads};
use crate::mover::Body;
use crate::walk::town::Town;
use replica::pose::ControllerInput;

struct Both {
    order: Id,
    crew: Id,
    front: Id,
    back: Id,
    walk: Id,
}

impl Joint for Both {
    fn carry_walk(&self, body: Id, order: Id, offset: [i64; 2]) -> Option<(Id, Id, Id)> {
        (body == self.back && order == self.order && offset == [-1_400_000, 0])
            .then_some((self.crew, self.front, self.walk))
    }
    fn crews(&mut self, _: Micros) -> Vec<(Id, Vec<Id>)> {
        vec![(self.crew, vec![self.front, self.back])]
    }
    fn admit(
        &mut self,
        _: Id,
        _: Micros,
        _: &Controller,
        _: &dyn Fn(Id) -> Option<[Body; 2]>,
    ) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Case {
    Go,
    Stopped,
    Denied,
    Displaced,
    Duplicate,
    NoInput,
    ChangedWalk,
    RefusedFrame,
}

#[test]
fn i9422_the_generated_input_belongs_to_its_own_order_and_outlives_neither_driver() {
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let ground = im.nodes["ground"];
    let hd = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let doors = crate::links::Doors::new(hd, im.rules, im.tree.to_state().next);
    let mut town = Town::new(im.tree, ground, doors).unwrap();
    for reverse in [false, true] {
        for case in [
            Case::Go,
            Case::Stopped,
            Case::Denied,
            Case::Displaced,
            Case::Duplicate,
            Case::NoInput,
            Case::ChangedWalk,
            Case::RefusedFrame,
        ] {
            exercise(&mut town, ground, reverse, case);
        }
    }
}

fn exercise(town: &mut Town, ground: Id, reverse: bool, case: Case) {
    let mut w = if case == Case::RefusedFrame {
        world()
    } else {
        // A controller probe must use the same surface and triangle
        // numbering as the follower guard, not the flat test square.
        let mut w = world_on(Some(ground));
        let surfaces = town
            .surfaces_for(replica::kinds::sizes::Size::Standard)
            .unwrap();
        w.floors.insert(ground, surfaces[&ground].clone());
        w
    };
    let (front, back) = if reverse {
        (w.body(1400, 5000), w.body(0, 5000))
    } else {
        let b = w.body(0, 5000);
        (w.body(1400, 5000), b)
    };
    let seated = w.body(0, 300);
    let queue = w.intent(
        seated,
        "souls:queue",
        Some(w.chair),
        vec![(1, Value::Text(name("souls:sit")))],
        10_000_000,
    );
    let ticket = w.accept(&queue).unwrap();
    let mut follow = w.intent(
        back,
        "souls:follow",
        Some(front),
        vec![(
            4,
            Value::Array(vec![super::super::int(-1_400_000), Value::Uint(0)]),
        )],
        20_000_000,
    );
    w.accept(&follow).unwrap();
    assert!(
        w.orders
            .fixed_place(back, w.orders.open[&back].driver, 0)
            .is_none()
    );
    follow.sequence = 0;
    let order = w.accept(&follow).unwrap();
    let d = w.orders.open[&back].driver;
    assert!(w.orders.fixed_place(back, d, follow.expiry).is_none());
    let wh = W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    };
    w.orders.freed(&wh, w.chair);
    let mut r = Runner::new(TICK);
    r.controller = w.c;
    let driver = r.controller.claim(front, &script()).unwrap();
    let to = Vec3::new(1_400_000, 0, 6_000_000);
    r.runs.push(Run {
        body: front,
        driver,
        skill: Box::new(skills::walk::Walk { to }),
    });
    let walk = w.mint.mint().unwrap();
    r.asks
        .insert(front, (crate::spots::Target::new(w.floor, to), walk));
    let both = Both {
        order,
        crew: w.mint.mint().unwrap(),
        front,
        back,
        walk,
    };
    let (takes, mut staged) = w.orders.stage(&mut r.controller, &wh, 0);
    assert_eq!(takes.len(), 1);
    assert_eq!(takes[0].intent, ticket);
    let moving = |id| (id == front).then_some(walk);
    assert!(staged.controls.iter().any(|v| v.0 == back));
    let followers = Followers::take(&r, &w.orders, &both, 0, &mut staged, moving);
    assert!(!staged.controls.iter().any(|v| v.0 == back));
    w.orders.finish(&mut r.controller, &staged, 0);
    w.orders.taken(&wh, w.chair);
    let before = w.orders.log.len();
    let speed = Vec3::new(0, 0, 1_400_000);
    let mut walks = Staged::default();
    let input = ControllerInput {
        velocity: speed,
        mode: Mode::Surface,
    };
    walks.controls.push((front, driver, input));
    match case {
        Case::Denied => r.controller.release(front, driver).unwrap(),
        Case::Displaced => {
            r.controller
                .set(back, d, Set::Velocity(speed, Mode::Surface))
                .unwrap();
            r.controller.release(back, d).unwrap();
        }
        Case::Stopped => walks.controls[0].2.velocity = Vec3::ZERO,
        Case::Duplicate => walks.controls.push((front, driver, input)),
        Case::NoInput => walks.controls.clear(),
        Case::ChangedWalk => r.asks.get_mut(&front).unwrap().1 = order,
        _ => {}
    }
    let refused = hand_on_threads(&walks, &mut r.controller, 4);
    assert_eq!(!refused.is_empty(), case == Case::Denied);
    followers.apply(&mut r, town, &mut w.orders, &both, &walks, &refused);
    let selected = if case == Case::Go { speed } else { Vec3::ZERO };
    assert_eq!(
        r.controller.input(back).unwrap().velocity,
        selected,
        "{case:?}"
    );
    assert_eq!(
        w.orders.log.len(),
        before + usize::from(case != Case::Displaced),
        "{case:?}"
    );
    if case != Case::Displaced {
        let e = &w.orders.log[before];
        assert_eq!(e.envelope.cause, Cause::Intent(order));
        assert_eq!(event(e).name.as_str(), INPUT);
        assert_eq!(event(e).fields[&2], super::super::xyz(selected));
        assert_eq!(w.orders.open(back).unwrap().intent, order);
    }

    if case == Case::Go {
        let parts = parts_of(w.floor, &w.orders);
        let take = w
            .orders
            .log
            .iter()
            .position(|e| event(e).name.as_str() == TAKE)
            .unwrap();
        assert!(take < before);
        assert_eq!(
            w.orders.log[take].envelope.at,
            w.orders.log[before].envelope.at
        );
        r.controller.release(back, d).unwrap();
        let mut resumed = Orders::new();
        assert_eq!(
            resumed
                .resume(&mut r.controller, &wh, &parts, TICK)
                .unwrap(),
            vec![order]
        );
        assert_eq!(r.controller.input(back).unwrap().velocity, Vec3::ZERO);
        assert!(resumed.open(seated).is_none());
    }
}
