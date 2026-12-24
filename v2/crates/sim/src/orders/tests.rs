//! B7's checks (#2726): each of the three orders starts from one intent and ends by name (A1, A2); every input it
//! produces is logged with its intent as cause and its Soul as actor (A3); thirty bodies queue for one chair and take
//! it in arrival order, each once (A4); an order with no expiry, and one of any other kind, is refused by name (A5);
//! and the orders are handed back from the log after a restart (the proof's last item).
//!
//! `cargo test -p sim --lib orders -- --nocapture` prints the log excerpts.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use replica::bodies::{Class, Family, Resource, SkillShape, Want};
use replica::effects::{
    Actor, Cause, Effect, Event, Header, Part, Refusal, fixture_bytes, read_id, schema_hash,
};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Minter, Purpose, Scope};
use replica::intents::{CANCEL, Intent, Target as Aim};
use replica::moves::{Effector, Move, Place};
use replica::pose::{Frame, Mode, Quat, Support, Vec3};
use replica::time::Micros;
use replica::world_model::show;

use super::{
    ARRIVED, CANCELLED, DISPLACED, DONE, EXPIRED, INPUT, NO_EXPIRY, NO_WAY, Orders, REPLACED,
    SlotAt, TAKE, TARGET_GONE, Take, Where, end_reason,
};
use crate::controller::{Controller, Driver, Part as Set, Stance};
use crate::ground::Piece;
use crate::host::restart::ORDER;
use crate::mover::Surface;
use crate::moves::{Moves, Reach, load};
use crate::slots::{PlaceAt, Request, Slots};
use crate::spots::Ground;
use crate::timers::DueList;

const CHAIR: &str = include_str!("../../../replica/fixtures/seats/chair.diag");
const TICK: Micros = 50_000;
/// A doorway across the line, z from 2.3 m to 3.2 m: no spot is given in it.
const DOOR: (i64, i64) = (2_300_000, 3_200_000);
const HALF: i64 = 29_000_000;

#[test]
fn precise_follow_rejects_invalid_duration_without_claims_or_effects() {
    let mut w = world();
    let body = w.body(0, 0);
    let leader = w.body(1400, 0);
    let i = w.intent(
        body,
        "souls:follow",
        Some(leader),
        vec![(
            4,
            Value::Array(vec![super::int(-1_399_999), Value::Uint(0)]),
        )],
        20_000_000,
    );
    for tick in [0, -1] {
        let wh = W {
            floor: w.floor,
            slots: &w.slots,
            gone: false,
        };
        let error = w
            .orders
            .accept_precise_follow(&mut w.c, &wh, &i, w.mint.mint().unwrap(), 0, tick)
            .unwrap_err();
        assert_eq!(error.name, "order-follow-arrival");
        assert!(w.orders.open(body).is_none());
        assert!(w.orders.log.is_empty());
        assert!(w.c.claims(body).unwrap().running().is_empty());
    }
    let mut public = i.clone();
    public.parameters.insert(6, Value::Uint(1));
    assert_eq!(
        w.accept(&public).unwrap_err().name,
        "order-parameter-unknown"
    );
}

#[test]
fn precise_follow_restart_ends_the_profile_before_any_input() {
    let mut w = world();
    let body = w.body(0, 0);
    let leader = w.body(1400, 0);
    let i = w.intent(
        body,
        "souls:follow",
        Some(leader),
        vec![(
            4,
            Value::Array(vec![super::int(-1_399_999), Value::Uint(0)]),
        )],
        20_000_000,
    );
    let id = w.mint.mint().unwrap();
    let wh = W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    };
    w.orders
        .accept_precise_follow(&mut w.c, &wh, &i, id, 0, TICK)
        .unwrap();
    assert_eq!(
        w.orders.follow_arrival(body),
        skills::close::FollowArrival::Exact { tick: TICK }
    );
    let hd = header(w.floor);
    let parts = vec![Part::of_effects(hd.hash().to_bytes(), w.orders.log.clone()).unwrap()];
    let drivers: Vec<_> =
        w.c.claims(body)
            .unwrap()
            .running()
            .keys()
            .copied()
            .collect();
    for driver in drivers {
        w.c.release(body, driver).unwrap();
    }
    let before = w.c.body(body).unwrap().pose;
    w.orders = Orders::new();
    assert!(
        w.orders
            .resume(&mut w.c, &wh, &parts, 1)
            .unwrap()
            .is_empty()
    );
    assert!(w.orders.open(body).is_none());
    assert!(w.orders.stage(&mut w.c, &wh, 1).1.controls.is_empty());
    assert_eq!(w.c.body(body).unwrap().pose, before);
    let ended: Vec<_> = w
        .orders
        .log
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter_map(end_reason)
        .collect();
    assert_eq!(ended, vec!["souls:follow-arrival-restart"]);
    assert!(
        !w.orders
            .log
            .iter()
            .flat_map(|e| e.events.iter().flatten())
            .any(|e| e.name.as_str() == INPUT)
    );
}

#[test]
fn precise_follow_yields_to_a_newer_ordinary_order() {
    let mut w = world();
    let body = w.body(0, 0);
    let leader = w.body(1400, 0);
    let i = w.intent(
        body,
        "souls:follow",
        Some(leader),
        vec![(
            4,
            Value::Array(vec![super::int(-1_399_999), Value::Uint(0)]),
        )],
        20_000_000,
    );
    let wh = W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    };
    w.orders
        .accept_precise_follow(&mut w.c, &wh, &i, w.mint.mint().unwrap(), 0, TICK)
        .unwrap();
    let newer = w.intent(body, "souls:hold", None, vec![], 20_000_000);
    let id = w.accept(&newer).unwrap();
    assert_eq!(w.orders.open(body).unwrap().intent, id);
    assert_eq!(
        w.orders.follow_arrival(body),
        skills::close::FollowArrival::Ordinary
    );
    assert_eq!(w.c.input(body).unwrap().velocity, Vec3::ZERO);
}

fn name(t: &str) -> Name {
    Name::new(t).expect("a name")
}

fn mv(n: &str) -> Move {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../replica/fixtures/moves");
    load(&dir)
        .expect("the fixture moves")
        .into_iter()
        .find(|m| m.name.as_str() == n)
        .expect("in the fixtures")
}

fn family() -> Family {
    let r = |n: &str, class, slot| Resource {
        name: name(n),
        class,
        slot,
    };
    Family {
        name: name("souls:humanoid"),
        resources: vec![
            r("souls:leg-left", Class::Locomotion, None),
            r("souls:leg-right", Class::Locomotion, None),
            r("souls:hand-left", Class::Manipulator, Some(1)),
            r("souls:hand-right", Class::Manipulator, Some(2)),
        ],
    }
}

/// A script driver on the legs, which nothing cancels: a body the test walks itself.
fn script() -> SkillShape {
    SkillShape {
        name: name("test:script"),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    }
}

/// The ground and the slots as the orders read them: a flat floor 58 m square, a doorway across it, and the chair's
/// slot unless it is gone.
struct W<'a> {
    floor: Id,
    slots: &'a Slots,
    gone: bool,
}

impl Ground for W<'_> {
    fn stand(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let on = Vec3::new(p.x, 0, p.z);
        (node == self.floor && p.x.abs() <= HALF && p.z.abs() <= HALF).then_some((on, on))
    }

    fn passage(&self, _: Id, p: Vec3) -> bool {
        DOOR.0 <= p.z && p.z <= DOOR.1
    }

    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(super::apart(a, b))
    }
}

impl Where for W<'_> {
    fn toward(&self, _: Id, to: Vec3) -> Option<Vec3> {
        // This floor is flat and nothing stands on it: its supported way is straight.
        self.stand(self.floor, to).map(|(on, _)| on)
    }
    fn slot(&self, thing: Id) -> Option<SlotAt> {
        if self.gone {
            return None;
        }
        let at = self.slots.place(thing)?;
        Some(SlotAt {
            floor: at.floor,
            stand: at.stand().ok()?,
            point: at.point,
        })
    }
}

/// Each body's point (its feet, or the slot's point while in it) and the chair's named points, for B2's reach.
struct Geo(BTreeMap<Id, Vec3>, BTreeMap<&'static str, Vec3>);

impl Reach for Geo {
    fn distance(&self, body: Id, _: &Effector, _: Option<&Name>, _: Id, p: &Name) -> Option<i64> {
        let (a, b) = (self.0.get(&body)?, self.1.get(p.as_str())?);
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        i64::try_from((d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)).isqrt()).ok()
    }
}

struct World {
    c: Controller,
    due: DueList,
    mint: Minter,
    moves: Moves,
    slots: Slots,
    floors: BTreeMap<Id, Surface>,
    floor: Id,
    chair: Id,
    gone: bool,
    /// #9076: a thing carried into a closed container, and the bodies whose Souls it is kept from.
    shut: Option<(Id, BTreeSet<Id>)>,
    orders: Orders,
    now: Micros,
    bodies: Vec<Id>,
    /// Bodies the test walks itself: driver, velocity, ticks left.
    scripted: BTreeMap<Id, (Driver, Vec3, u32)>,
    sequences: BTreeMap<Id, u64>,
}

fn world() -> World {
    let mut mint = Minter::new(Scope([0xb7; 16]));
    let floor = mint.mint().expect("id");
    let corners = vec![
        [-29_000, 0, -29_000],
        [29_000, 0, -29_000],
        [29_000, 0, 29_000],
        [-29_000, 0, 29_000],
    ];
    let surface = Surface::new(
        floor,
        vec![Piece {
            outline: vec![corners.clone()],
            vertices: corners,
            triangles: vec![[0, 2, 1], [0, 3, 2]],
            ground: crate::gaits::Ground::Dry,
        }],
    );
    let chair = mint.mint().expect("id");
    let place = Place::from_value(
        &decode(&fixture_bytes(CHAIR).expect("bytes"))
            .expect("decodes")
            .value,
    )
    .expect("the chair's place");
    let mut slots = Slots::new();
    slots
        .add(PlaceAt {
            thing: chair,
            point: Vec3::new(0, place.height, 0),
            place,
            facing: Quat::IDENTITY,
            floor,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })
        .expect("a place");
    World {
        c: Controller::new(),
        due: DueList::new(),
        mint,
        moves: Moves::new(),
        slots,
        floors: BTreeMap::from([(floor, surface)]),
        floor,
        chair,
        gone: false,
        shut: None,
        orders: Orders::new(),
        now: 0,
        bodies: Vec::new(),
        scripted: BTreeMap::new(),
        sequences: BTreeMap::new(),
    }
}

impl World {
    /// A humanoid standing at (`x`, `z`) mm.
    fn body(&mut self, x: i64, z: i64) -> Id {
        let id = self.mint.mint().expect("id");
        let frame = Frame {
            node: self.floor,
            slot: None,
        };
        let b = self.floors[&self.floor]
            .place(id, frame, Vec3::new(x * 1000, 0, z * 1000), Quat::IDENTITY)
            .expect("placed");
        self.c.add(family(), b).expect("added");
        self.bodies.push(id);
        id
    }

    fn at(&self, body: Id) -> Vec3 {
        self.c.body(body).expect("a body").pose.position
    }

    fn geo(&self) -> Geo {
        let at = self.slots.place(self.chair).expect("the chair");
        let points = BTreeMap::from([
            ("souls:slot", at.point),
            ("souls:stand", at.stand().expect("a stand point")),
        ]);
        let bodies = self
            .bodies
            .iter()
            .map(|&b| {
                let p = self.c.body(b).expect("a body").pose;
                (
                    b,
                    if p.support == Support::Slot {
                        at.point
                    } else {
                        p.position
                    },
                )
            })
            .collect();
        Geo(bodies, points)
    }

    /// An intent of `actor`'s, its next sequence.
    fn intent(
        &mut self,
        actor: Id,
        verb: &str,
        target: Option<Id>,
        params: Vec<(u64, Value)>,
        expiry: Micros,
    ) -> Intent {
        let s = self.sequences.entry(actor).or_default();
        *s += 1;
        Intent {
            actor: Actor::Soul(actor),
            verb: name(verb),
            target: target.map(Aim::Node),
            parameters: params.into_iter().collect(),
            sequence: *s,
            basis: Value::Array(vec![
                Value::Bytes(vec![0; 16]),
                actor.to_value(),
                Value::Uint(0),
                Value::Uint(0),
            ]),
            expiry,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        }
    }

    fn accept(&mut self, i: &Intent) -> Result<Id, Refusal> {
        let id = self.mint.mint().expect("id");
        let w = W {
            floor: self.floor,
            slots: &self.slots,
            gone: self.gone,
        };
        self.orders.accept(&mut self.c, &w, i, id, self.now)?;
        Ok(id)
    }

    /// The test walks `body` itself at `v` for `ticks` ticks.
    fn script(&mut self, body: Id, v: Vec3, ticks: u32) {
        let d = self.c.claim(body, &script()).expect("a script claim");
        self.scripted.insert(body, (d, v, ticks));
    }

    /// Fires every timer due by now (B2's moves, B3's slot).
    fn fire(&mut self) {
        while let Some(t) = self.due.fire(self.now) {
            let geo = self.geo();
            let w = &mut *self;
            let _ = w.slots.fire(
                &mut w.c,
                &mut w.due,
                &mut w.mint,
                &mut w.moves,
                &geo,
                &w.floors,
                &t,
            );
        }
    }

    /// One tick: the orders, the test's own scripts, the timers, then the controller.
    fn tick(&mut self) -> Vec<Take> {
        self.tick_with(false)
    }

    /// [`Self::tick`], with the chair's way always taken when `taken` ([`Taken`]).
    fn tick_with(&mut self, taken: bool) -> Vec<Take> {
        let takes = {
            let w = Kept(
                W {
                    floor: self.floor,
                    slots: &self.slots,
                    gone: self.gone,
                },
                self.shut.as_ref(),
            );
            if taken {
                self.orders.step(&mut self.c, &Taken(w.0), self.now)
            } else {
                self.orders.step(&mut self.c, &w, self.now)
            }
        };
        let mut done = Vec::new();
        for (b, (d, v, left)) in self.scripted.iter_mut() {
            let v = if *left == 0 { Vec3::ZERO } else { *v };
            self.c
                .set(*b, *d, Set::Velocity(v, Mode::Surface))
                .expect("the script's input");
            if *left == 0 {
                done.push((*b, *d));
            }
            *left = left.saturating_sub(1);
        }
        for (b, d) in done {
            self.scripted.remove(&b);
            let _ = self.c.release(b, d);
        }
        self.fire();
        let stepped = self.c.step(&self.floors, TICK, self.now);
        assert!(stepped.refused.is_empty(), "{:?}", stepped.refused);
        self.now += TICK;
        takes
    }

    fn sit(&mut self, body: Id) -> Result<u64, Refusal> {
        let geo = self.geo();
        let sit = mv("souls:sit");
        let w = &mut *self;
        let r = w.slots.commit(
            &mut w.c,
            &mut w.due,
            &mut w.mint,
            &mut w.moves,
            &geo,
            &w.floors,
            &[Request {
                body,
                thing: w.chair,
                slot: None,
                mv: &sit,
                stance: Stance::Sit,
            }],
            w.now,
        );
        r.into_iter().next().expect("one answer").1
    }

    fn rise(&mut self, body: Id) {
        let geo = self.geo();
        let rise = mv("souls:rise");
        let w = &mut *self;
        w.slots
            .rise(
                &mut w.c,
                &mut w.due,
                &mut w.mint,
                &mut w.moves,
                &geo,
                body,
                &rise,
                w.now,
            )
            .expect("rises");
    }

    fn seated(&self, body: Id) -> bool {
        self.slots.holder(self.chair) == Some(body)
            && self
                .c
                .body(body)
                .is_some_and(|b| b.pose.support == Support::Slot)
    }

    /// Each order's end, by intent.
    fn ends(&self) -> BTreeMap<Id, String> {
        let mut out = BTreeMap::new();
        for e in &self.orders.log {
            for ev in e.events.iter().flatten() {
                if let Some(r) = end_reason(ev) {
                    out.insert(read_id(&ev.fields[&1]).expect("an intent"), r.to_owned());
                }
            }
        }
        out
    }
}

fn event(e: &Effect) -> &Event {
    &e.events.as_ref().expect("events")[0]
}

fn excerpt(e: &Effect) -> String {
    let ev = event(e);
    let cause = match e.envelope.cause {
        Cause::Intent(i) => show(i),
        c => format!("{c:?}"),
    };
    let actor = match e.envelope.actor {
        Actor::Soul(s) => format!("soul {}", show(s)),
        a => format!("{a:?}"),
    };
    let rest: Vec<String> = ev
        .fields
        .iter()
        .filter(|(k, _)| **k != 1 && **k != 6)
        .map(|(k, v)| match (read_id(v), v) {
            (Ok(i), _) => format!("{k}: {}", show(i)),
            (_, Value::Text(n)) => format!("{k}: {}", n.as_str()),
            _ => format!("{k}: {v:?}"),
        })
        .collect();
    format!(
        "#{:<4} {:>8} µs  {:<22} cause intent {cause}  actor {actor}  {}",
        e.envelope.sequence,
        e.envelope.at,
        ev.name.as_str(),
        rest.join(", ")
    )
}

/// A3: every effect an order wrote is caused by its intent, acted by its Soul, on its body; an input names the same
/// intent it is caused by.
fn every_effect_is_its_orders(w: &World, starts: &BTreeMap<Id, Id>) {
    for e in &w.orders.log {
        let Cause::Intent(i) = e.envelope.cause else {
            panic!("an order's effect is caused by its intent: {e:?}")
        };
        let body = starts[&i];
        assert_eq!(e.envelope.actor, Actor::Soul(body), "{}", excerpt(e));
        assert_eq!(e.envelope.node, body, "{}", excerpt(e));
        let ev = event(e);
        if ev.name.as_str() != ORDER {
            assert_eq!(
                read_id(&ev.fields[&1]).expect("an intent"),
                i,
                "{}",
                excerpt(e)
            );
        }
    }
}

#[test]
fn a1_a2_a3_each_order_starts_from_one_intent_ends_by_name_and_logs_its_inputs() {
    let mut w = world();
    let leader = w.body(-5_000, -10_000);
    let (h, f, x, r, d, g) = (
        w.body(-8_000, -8_000),
        w.body(-5_000, -12_000),
        w.body(8_000, -8_000),
        w.body(-6_000, -12_000),
        w.body(5_000, 8_000),
        w.body(-5_000, 8_000),
    );
    w.script(leader, Vec3::new(1_000_000, 0, 0), 1_000);
    let chair = w.chair;
    let sit = || vec![(1, Value::Text(name("souls:sit")))];
    let mut starts = BTreeMap::new();
    let mut want = BTreeMap::new();
    let hands = Value::Array(vec![Value::Text(name("souls:hand-left"))]);
    let mut start = |w: &mut World, who: Id, i: Intent, end: &'static str| {
        let id = w
            .accept(&i)
            .unwrap_or_else(|r| panic!("{}: {r}", i.verb.as_str()));
        starts.insert(id, who);
        want.insert(id, end);
        id
    };
    let i = w.intent(
        h,
        "souls:hold",
        None,
        vec![(1, Value::Uint(2)), (2, hands.clone())],
        1_000_000,
    );
    start(&mut w, h, i, EXPIRED);
    let i = w.intent(f, "souls:follow", Some(leader), Vec::new(), 2_000_000);
    start(&mut w, f, i, EXPIRED);
    let i = w.intent(x, "souls:hold", None, Vec::new(), 10_000_000);
    start(&mut w, x, i, CANCELLED);
    let i = w.intent(r, "souls:follow", Some(leader), Vec::new(), 10_000_000);
    start(&mut w, r, i, REPLACED);
    let i = w.intent(d, "souls:queue", Some(chair), sit(), 10_000_000);
    start(&mut w, d, i, DISPLACED);
    let i = w.intent(g, "souls:queue", Some(chair), sit(), 10_000_000);
    start(&mut w, g, i, TARGET_GONE);
    for t in 0..60 {
        if t == 5 {
            // Cancel x's hold; replace r's follow with a hold; d walks away (a claim on its legs).
            let mut cancel = w.intent(x, CANCEL, None, Vec::new(), 10_000_000);
            cancel.replaces = Some(1);
            w.accept(&cancel).expect("a cancel");
            let mut hold = w.intent(r, "souls:hold", None, Vec::new(), 2_500_000);
            hold.replaces = Some(1);
            start(&mut w, r, hold, EXPIRED);
            w.script(d, Vec3::new(1_000_000, 0, 0), 10);
        }
        if t == 8 {
            w.gone = true;
        }
        assert!(w.tick().is_empty(), "no slot freed");
    }
    println!("B7 orders and their ends (A1, A2, A3):");
    for e in &w.orders.log {
        println!("  {}", excerpt(e));
    }
    // A1: one intent, one record of an order.
    for (id, who) in &starts {
        let records = w
            .orders
            .log
            .iter()
            .filter(|e| event(e).name.as_str() == ORDER && e.envelope.cause == Cause::Intent(*id))
            .count();
        assert_eq!(records, 1, "{}: one record", show(*who));
    }
    // A2: each end is the named effect wanted, and no order is left open.
    let ends = w.ends();
    for (id, end) in &want {
        assert_eq!(
            ends.get(id).map(String::as_str),
            Some(*end),
            "{}",
            show(starts[id])
        );
    }
    for who in [h, f, x, r, d, g] {
        assert!(w.orders.open(who).is_none(), "{} still open", show(who));
    }
    // A3: every input is the order's own, and each order produced some.
    every_effect_is_its_orders(&w, &starts);
    for id in starts.keys() {
        let inputs = w
            .orders
            .log
            .iter()
            .filter(|e| event(e).name.as_str() == INPUT && e.envelope.cause == Cause::Intent(*id))
            .count();
        assert!(inputs > 0, "{}: no input logged", show(starts[id]));
    }
    // The follower walked after its leader while the order lasted.
    let from = Vec3::new(-5_000_000, 0, -12_000_000);
    assert!(
        super::apart(from, w.at(f)) > 1_000_000,
        "the follower moved: {:?}",
        w.at(f)
    );
}

#[test]
fn a4_thirty_bodies_queue_for_one_chair_and_take_it_in_arrival_order_each_once() {
    let mut w = world();
    let chair = w.chair;
    // One body holds the chair at the start.
    let first = w.body(0, 300);
    w.sit(first).expect("sits");
    for _ in 0..40 {
        w.tick();
    }
    assert!(w.seated(first));
    // Thirty bodies scattered beside the room, minted in id order; they queue in another order.
    let ids: Vec<Id> = (0..30)
        .map(|i| w.body(-9_000 + (i % 6) * 3_000, -6_000 - (i / 6) * 2_000))
        .collect();
    let arrival: Vec<Id> = (0..30).map(|k| ids[(k * 7) % 30]).collect();
    assert_ne!(arrival, ids, "arrival is not id order");
    let mut starts = BTreeMap::new();
    for &b in &arrival {
        let i = w.intent(
            b,
            "souls:queue",
            Some(chair),
            vec![(1, Value::Text(name("souls:sit")))],
            3_000_000_000,
        );
        starts.insert(w.accept(&i).expect("queues"), b);
    }
    assert_eq!(w.orders.line(chair), arrival);
    // They walk to their spots.
    for _ in 0..1_200 {
        w.tick();
    }
    let spots: Vec<Vec3> = arrival
        .iter()
        .map(|b| w.orders.spot(*b).expect("a spot"))
        .collect();
    for (k, (b, p)) in arrival.iter().zip(&spots).enumerate() {
        assert!(
            super::apart(w.at(*b), *p) <= ARRIVED,
            "{k}: {} not on its spot",
            show(*b)
        );
        assert!(
            !(DOOR.0 <= p.z && p.z <= DOOR.1),
            "{k}: a spot in the doorway at {p:?}"
        );
        if k > 0 {
            assert!(p.z > spots[k - 1].z, "the line goes back from the chair");
        }
    }
    println!(
        "B7 the line of thirty (A4): spots at z = {:?} mm; none in the doorway {}..{} mm",
        spots.iter().map(|p| p.z / 1000).collect::<Vec<_>>(),
        DOOR.0 / 1000,
        DOOR.1 / 1000
    );
    // Each time the chair frees, the head takes it; then it rises for the next.
    let mut holder = first;
    let mut sat = Vec::new();
    let mut takes = 0;
    for (round, &next) in arrival.iter().enumerate() {
        w.rise(holder);
        let mut n = 0;
        while w.slots.holder(chair).is_some() {
            assert!(w.tick().is_empty(), "nothing taken while held");
            n += 1;
            assert!(n < 200, "the rise ends");
        }
        // The one who rose walks off; the change wakes the line.
        w.script(holder, Vec3::new(2_000_000, 0, 0), 20);
        w.orders.freed(
            &W {
                floor: w.floor,
                slots: &w.slots,
                gone: false,
            },
            chair,
        );
        let mut took = Vec::new();
        for _ in 0..400 {
            took = w.tick();
            if !took.is_empty() {
                break;
            }
        }
        assert_eq!(took.len(), 1, "round {round}: one take");
        let t = took.remove(0);
        assert_eq!(t.body, next, "round {round}: the head, in arrival order");
        assert_eq!(t.act.as_str(), "souls:sit");
        w.sit(t.body).expect("the head sits");
        for _ in 0..60 {
            assert!(w.tick().is_empty(), "once: no take while the chair is held");
        }
        assert!(w.seated(t.body), "round {round}: seated");
        takes += 1;
        sat.push(t.body);
        holder = t.body;
    }
    assert_eq!(sat, arrival, "the chair taken in arrival order");
    assert_eq!(takes, 30);
    let logged: Vec<Id> = w
        .orders
        .log
        .iter()
        .filter(|e| event(e).name.as_str() == TAKE)
        .map(|e| e.envelope.node)
        .collect();
    assert_eq!(logged, arrival, "one take each, logged in arrival order");
    let ends = w.ends();
    assert!(
        starts
            .keys()
            .all(|i| ends.get(i).map(String::as_str) == Some(DONE))
    );
    every_effect_is_its_orders(&w, &starts);
    println!("B7 the first three takes and their ends:");
    for e in w
        .orders
        .log
        .iter()
        .filter(|e| matches!(event(e).name.as_str(), TAKE) || end_reason(event(e)) == Some(DONE))
        .take(6)
    {
        println!("  {}", excerpt(e));
    }
    println!("B7 seated in arrival order: 30 of 30, each took once");
}

#[test]
fn a5_no_expiry_and_any_other_kind_are_refused_by_name() {
    let mut w = world();
    let b = w.body(0, -5_000);
    let leader = w.body(0, -8_000);
    let chair = w.chair;
    let cases: Vec<(&str, Intent, &str)> = vec![
        (
            "a hold with no expiry",
            w.intent(b, "souls:hold", None, Vec::new(), 0),
            NO_EXPIRY,
        ),
        (
            "a follow to the end of time",
            w.intent(b, "souls:follow", Some(leader), Vec::new(), Micros::MAX),
            NO_EXPIRY,
        ),
        (
            "a queue for a day",
            w.intent(b, "souls:queue", Some(chair), Vec::new(), 86_400_000_000),
            "order-expiry-too-long",
        ),
        (
            "wait until a time",
            w.intent(b, "souls:wait-until", None, Vec::new(), 1_000_000),
            "order-unknown",
        ),
        (
            "when he jabs, block",
            w.intent(b, "souls:when", Some(leader), Vec::new(), 1_000_000),
            "order-unknown",
        ),
        (
            "an act is not an order",
            w.intent(b, "eden:sit", Some(chair), Vec::new(), 1_000_000),
            "order-unknown",
        ),
        (
            "a hold with a condition",
            w.intent(
                b,
                "souls:hold",
                None,
                vec![(9, Value::Text(name("souls:if-jabbed")))],
                1_000_000,
            ),
            "order-parameter-unknown",
        ),
    ];
    for (what, i, want) in cases {
        let r = w.accept(&i).expect_err(what);
        println!("B7 refused (A5): {what:<28} {} ({})", r.name, r.detail);
        assert_eq!(r.name, want, "{what}");
    }
    assert!(w.orders.log.is_empty(), "a refusal writes nothing");
    assert!(w.orders.open(b).is_none());
}

fn header(root: Id) -> Header {
    let v = Value::Map(
        [
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"souls/orders-test/1").to_bytes()),
            ),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(Vec::new())),
            (7, Value::Array(Vec::new())),
        ]
        .into(),
    );
    Header::read(&encode(&v).expect("bytes")).expect("a header")
}

#[test]
fn orders_are_handed_back_from_the_log_after_a_restart() {
    let mut w = world();
    let chair = w.chair;
    let (h, f, q, leader) = (
        w.body(-3_000, -3_000),
        w.body(3_000, -3_000),
        w.body(0, 6_000),
        w.body(3_000, -6_000),
    );
    let mut starts = BTreeMap::new();
    let i = w.intent(
        h,
        "souls:hold",
        None,
        vec![(1, Value::Uint(3))],
        600_000_000,
    );
    starts.insert(w.accept(&i).expect("a hold"), h);
    let i = w.intent(f, "souls:follow", Some(leader), Vec::new(), 1_000_000);
    starts.insert(w.accept(&i).expect("a follow"), f);
    let i = w.intent(q, "souls:queue", Some(chair), Vec::new(), 600_000_000);
    starts.insert(w.accept(&i).expect("a queue"), q);
    for _ in 0..10 {
        w.tick();
    }
    // The log as parts on disk; the process dies.
    let hd = header(w.floor);
    let parts: Vec<Part> = w
        .orders
        .log
        .iter()
        .map(|e| {
            let v = Value::Map(
                [
                    (1, Value::Bytes(hd.hash().to_bytes())),
                    (2, Value::Array(vec![e.to_value()])),
                ]
                .into(),
            );
            Part::read(&encode(&v).expect("bytes")).expect("a part")
        })
        .collect();
    let before = w.orders.spot(q);
    w.orders = Orders::new();
    for b in [h, f, q] {
        let held: Vec<u64> =
            w.c.claims(b)
                .expect("a body")
                .running()
                .keys()
                .copied()
                .collect();
        for d in held {
            w.c.release(b, d).expect("released");
        }
    }
    // The restart, two seconds of world time later: the follow has expired by then.
    w.now += 2_000_000;
    let back = {
        let wh = W {
            floor: w.floor,
            slots: &w.slots,
            gone: false,
        };
        w.orders
            .resume(&mut w.c, &wh, &parts, w.now)
            .expect("resumes")
    };
    for e in &w.orders.log {
        println!("B7 after the restart: {}", excerpt(e));
    }
    let back: Vec<Id> = back.iter().map(|i| starts[i]).collect();
    assert_eq!(back, vec![h, q], "the hold and the queue are handed back");
    assert_eq!(
        w.ends().values().map(String::as_str).collect::<Vec<_>>(),
        vec![EXPIRED]
    );
    assert!(w.orders.open(f).is_none());
    assert_eq!(w.orders.line(chair), vec![q]);
    assert_eq!(w.orders.spot(q), before, "the queue keeps its spot");
    w.tick();
}

#[test]
fn served_soul_body_is_resolved_internally_and_restored_without_a_wire_body_field() {
    let mut w = world();
    let body = w.body(0, -5_000);
    let soul = Id::new(Scope([0x11; 16]), 99).unwrap();
    let mut i = w.intent(soul, "souls:hold", None, Vec::new(), 600_000_000);
    i.body = Some(body); // Only the authenticated world's resolver supplies this internal field.
    assert!(
        Intent::read(&encode(&i.to_value()).unwrap()).is_err(),
        "client-selected Soul body refused on wire"
    );
    let id = w.accept(&i).expect("resolved body accepted");
    assert_eq!(w.orders.open(body).unwrap().actor, Actor::Soul(soul));
    let ev = event(&w.orders.log[0]);
    let source = Intent::read(&encode(&ev.fields[&6]).unwrap()).expect("canonical source intent");
    assert_eq!(source.body, None, "no Soul-selected body on the wire");
    assert_eq!(source.actor, Actor::Soul(soul));
    let hd = header(w.floor);
    let bytes = encode(&Value::Map(
        [
            (1, Value::Bytes(hd.hash().to_bytes())),
            (
                2,
                Value::Array(w.orders.log.iter().map(Effect::to_value).collect()),
            ),
        ]
        .into(),
    ))
    .unwrap();
    let parts = vec![Part::read(&bytes).unwrap()];
    for d in
        w.c.claims(body)
            .unwrap()
            .running()
            .keys()
            .copied()
            .collect::<Vec<_>>()
    {
        w.c.release(body, d).unwrap();
    }
    w.orders = Orders::new();
    let wh = W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    };
    let back = w
        .orders
        .resume(&mut w.c, &wh, &parts, 1)
        .expect("restore trusted body");
    assert_eq!(back, vec![id]);
    assert_eq!(w.orders.open(body).unwrap().actor, Actor::Soul(soul));
}

/// The ordinary fixture with no supported way anywhere: its ground and slots are the same.
struct NoWay<'a>(W<'a>);

impl Ground for NoWay<'_> {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.0.passage(n, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.0.walk(an, a, bn, b)
    }
}

impl Where for NoWay<'_> {
    fn toward(&self, _: Id, _: Vec3) -> Option<Vec3> {
        None
    }
    fn slot(&self, thing: Id) -> Option<SlotAt> {
        self.0.slot(thing)
    }
}

/// B7c (#3593): a queue with no supported way to its spot ends `souls:no-way`, at once: its driver is released, it
/// takes nothing, and an unrelated body keeps walking.
#[test]
fn b7c_no_supported_way_ends_by_name_and_releases_the_legs() {
    let mut w = world();
    let blocked = w.body(5_000, 8_000);
    let other = w.body(-8_000, -8_000);
    let source = w.intent(
        blocked,
        "souls:queue",
        Some(w.chair),
        vec![(1, Value::Text(name("eden:sit")))],
        10_000_000,
    );
    let order = w.accept(&source).unwrap();
    w.script(other, Vec3::new(1_000_000, 0, 0), 20);
    let before = w.at(other);
    let no_way = NoWay(W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    });
    assert!(w.orders.step(&mut w.c, &no_way, w.now).is_empty());
    assert_eq!(w.ends().get(&order).map(String::as_str), Some(NO_WAY));
    assert!(w.orders.open(blocked).is_none());
    assert!(w.c.claims(blocked).unwrap().running().is_empty());
    for _ in 0..10 {
        assert!(w.tick().is_empty());
    }
    assert!(w.at(other).x > before.x);
    assert!(w.orders.log.iter().all(|e| event(e).name.as_str() != TAKE));
}

/// B7c: the slot's stand point at the same coordinates on another floor is not reached: the queue ends `souls:no-way`
/// and takes nothing.
#[test]
fn b7c_same_point_on_another_floor_takes_nothing() {
    let mut w = world();
    let body = w.body(0, 300);
    let mut place = w.slots.place(w.chair).unwrap().clone();
    place.floor = w.mint.mint().unwrap();
    w.slots = Slots::new();
    w.slots.add(place).unwrap();
    let source = w.intent(
        body,
        "souls:queue",
        Some(w.chair),
        vec![(1, Value::Text(name("eden:sit")))],
        10_000_000,
    );
    let order = w.accept(&source).unwrap();
    w.orders.freed(
        &W {
            floor: w.floor,
            slots: &w.slots,
            gone: false,
        },
        w.chair,
    );
    assert!(w.tick().is_empty());
    assert_eq!(w.ends().get(&order).map(String::as_str), Some(NO_WAY));
    assert!(w.c.claims(body).unwrap().running().is_empty());
    assert!(w.orders.log.iter().all(|e| event(e).name.as_str() != TAKE));
}

/// The ordinary fixture, with `thing` a closed container or in one: the world's hiding rule says it may not be named
/// ([`Where::thing_named`]).
struct Shut<'a>(W<'a>, Id);

impl Ground for Shut<'_> {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.0.passage(n, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.0.walk(an, a, bn, b)
    }
}

impl Where for Shut<'_> {
    fn toward(&self, body: Id, to: Vec3) -> Option<Vec3> {
        self.0.toward(body, to)
    }
    fn slot(&self, thing: Id) -> Option<SlotAt> {
        self.0.slot(thing)
    }
    fn thing_named(&self, thing: Id) -> bool {
        thing != self.1
    }
    fn kept_from(&self, _: Id, _: Id) -> bool {
        // The ordering bodies' Souls see in (its owners): their orders go on.
        false
    }
}

/// #9055: an order's own record ([`ORDER`]: its 3 and its intent, 6, name the target) is written for the ordering
/// body alone where its target may not be named, and for everyone where it may: a queue for a chair that is shut, and
/// beside it a follow of a body that is not and a hold. The world's log keeps the record whole, so a restart hands the
/// queue back from it, at its spot.
#[test]
fn i9055_an_orders_record_is_its_own_bodys_where_its_target_may_not_be_named() {
    use replica::world_model::Audience;
    let mut w = world();
    let chair = w.chair;
    let (h, f, q, leader) = (
        w.body(-3_000, -3_000),
        w.body(3_000, -3_000),
        w.body(0, 6_000),
        w.body(3_000, -6_000),
    );
    let accept = |w: &mut World, i: &Intent| {
        let id = w.mint.mint().expect("id");
        let shut = Shut(
            W {
                floor: w.floor,
                slots: &w.slots,
                gone: false,
            },
            chair,
        );
        w.orders.accept(&mut w.c, &shut, i, id, w.now).map(|()| id)
    };
    let i = w.intent(
        h,
        "souls:hold",
        None,
        vec![(1, Value::Uint(3))],
        600_000_000,
    );
    accept(&mut w, &i).expect("a hold");
    let i = w.intent(f, "souls:follow", Some(leader), Vec::new(), 600_000_000);
    accept(&mut w, &i).expect("a follow");
    let i = w.intent(q, "souls:queue", Some(chair), Vec::new(), 600_000_000);
    let queued = accept(&mut w, &i).expect("a queue");
    let records: BTreeMap<Id, Audience> = w
        .orders
        .log
        .iter()
        .filter(|e| event(e).name.as_str() == ORDER)
        .map(|e| (e.envelope.node, e.envelope.audience))
        .collect();
    assert_eq!(
        records,
        BTreeMap::from([
            (h, Audience::Everyone),
            (f, Audience::Everyone),
            (q, Audience::Of(q)),
        ]),
        "each order's record and who it is for"
    );
    let record = w
        .orders
        .log
        .iter()
        .find(|e| e.envelope.node == q && event(e).name.as_str() == ORDER)
        .expect("the queue's record");
    assert_eq!(
        event(record).fields.get(&3),
        Some(&chair.to_value()),
        "kept whole"
    );
    for _ in 0..10 {
        w.tick();
    }
    // Every other entry of the hold and the follow is for everyone, as before; the queue's are its body's own (#9076).
    for e in &w.orders.log {
        let want = if e.envelope.node == q {
            Audience::Of(q)
        } else {
            Audience::Everyone
        };
        assert_eq!(e.envelope.audience, want, "{}", excerpt(e));
    }
    let before = w.orders.spot(q);
    assert!(before.is_some(), "the queue has its spot");
    let parts = stopped(&mut w, &[h, f, q]);
    let back = {
        let shut = Shut(
            W {
                floor: w.floor,
                slots: &w.slots,
                gone: false,
            },
            chair,
        );
        w.orders
            .resume(&mut w.c, &shut, &parts, w.now)
            .expect("resumes")
    };
    assert!(back.contains(&queued), "the queue is handed back: {back:?}");
    assert_eq!(w.orders.line(chair), vec![q]);
    assert_eq!(w.orders.spot(q), before, "at its spot");
}

/// What a restart reads: the log as parts, the orders and the claims of `bodies` gone.
fn stopped(w: &mut World, bodies: &[Id]) -> Vec<Part> {
    let hd = header(w.floor);
    let part = |e: &Effect| {
        let v = Value::Map(
            [
                (1, Value::Bytes(hd.hash().to_bytes())),
                (2, Value::Array(vec![e.to_value()])),
            ]
            .into(),
        );
        Part::read(&encode(&v).expect("bytes")).expect("a part")
    };
    let parts = w.orders.log.iter().map(part).collect();
    w.orders = Orders::new();
    for b in bodies {
        let held = w.c.claims(*b).expect("a body").running();
        let held: Vec<u64> = held.keys().copied().collect();
        for d in held {
            w.c.release(*b, d).expect("released");
        }
    }
    parts
}

/// The ordinary fixture, with a thing carried into a closed container (#9076): not named, sat on by nobody, and kept from
/// the Souls of the bodies listed.
struct Kept<'a>(W<'a>, Option<&'a (Id, BTreeSet<Id>)>);

impl Ground for Kept<'_> {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.0.passage(n, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.0.walk(an, a, bn, b)
    }
}

impl Where for Kept<'_> {
    fn toward(&self, body: Id, to: Vec3) -> Option<Vec3> {
        self.0.toward(body, to)
    }
    fn slot(&self, thing: Id) -> Option<SlotAt> {
        self.0.slot(thing)
    }
    fn thing_named(&self, thing: Id) -> bool {
        self.1.is_none_or(|(t, _)| *t != thing)
    }
    fn kept_from(&self, thing: Id, body: Id) -> bool {
        self.1
            .is_some_and(|(t, from)| *t == thing && from.contains(&body))
    }
    fn rests_on(&self, thing: Id) -> bool {
        self.thing_named(thing)
    }
}

/// #9076: a queue accepted for a chair in the open, its record for everyone, and the chair then carried into a closed
/// container while the queue waits. For the one whose Soul is kept from it that is as a chair taken away
/// (`TARGET_GONE`). The one whose Soul sees into it (an owner) no longer takes the chair, as it did: the rule of #8878,
/// that nobody sits in there, is newer, and a queue for a place follows the same rule as sitting there directly
/// (`OUT_OF_SIGHT`). Both end at the next tick, each told to its own body and nothing else to anybody; so too when the
/// world was stopped as they waited and started again with the chair in there.
#[test]
fn i9076_a_queued_thing_carried_into_a_closed_container_ends_each_wait_for_its_place() {
    use replica::world_model::Audience;
    for restarted in [false, true] {
        let mut w = world();
        let chair = w.chair;
        let sitter = w.body(0, 300);
        w.sit(sitter).expect("sits");
        let (kept, sees) = (w.body(-6_000, -6_000), w.body(6_000, -6_000));
        let mut ids = BTreeMap::new();
        for b in [kept, sees] {
            let i = w.intent(
                b,
                "souls:queue",
                Some(chair),
                vec![(1, Value::Text(name("souls:sit")))],
                600_000_000,
            );
            ids.insert(b, w.accept(&i).expect("queues"));
        }
        for _ in 0..40 {
            assert!(w.tick().is_empty(), "the chair is held");
        }
        assert!(w.ends().is_empty(), "both wait: {:?}", w.ends());
        assert_eq!(w.orders.line(chair), vec![kept, sees]);
        let public = |e: &Effect| e.envelope.audience == Audience::Everyone;
        assert!(w.orders.log.iter().all(public), "in the open");
        if restarted {
            let parts = stopped(&mut w, &[kept, sees]);
            let there = W {
                floor: w.floor,
                slots: &w.slots,
                gone: false,
            };
            let back = w.orders.resume(&mut w.c, &there, &parts, w.now);
            assert_eq!(back.expect("resumes").len(), 2, "both wait again");
            assert_eq!(w.orders.line(chair), vec![kept, sees]);
        }
        w.shut = Some((chair, BTreeSet::from([kept])));
        let at = w.orders.log.len();
        for _ in 0..40 {
            assert!(w.tick().is_empty(), "nobody takes it");
        }
        let ends = w.ends();
        for (b, reason) in [(kept, TARGET_GONE), (sees, "souls:place-out-of-sight")] {
            assert_eq!(ends.get(&ids[&b]).map(String::as_str), Some(reason));
            assert!(w.orders.open(b).is_none());
            assert!(
                w.c.claims(b).unwrap().running().is_empty(),
                "its legs let go"
            );
        }
        assert!(w.orders.line(chair).is_empty());
        let told: BTreeMap<Id, Audience> = w.orders.log[at..]
            .iter()
            .map(|e| (e.envelope.node, e.envelope.audience))
            .collect();
        let own = [kept, sees].map(|b| (b, Audience::Of(b)));
        assert_eq!(told, BTreeMap::from(own), "each its own end");
        assert_eq!(w.orders.log[at..].len(), 2, "and nothing else");
    }
}

/// #9055, a follow: its record names its leader (3, and the intent, 6), so where the leader may not be named (in a
/// closed container) the record is the follower's own; a follow of a leader in the open is for everyone.
#[test]
fn i9076_a_follows_record_is_the_followers_own_where_its_leader_is_hidden() {
    use replica::world_model::Audience;
    let mut w = world();
    let (seen, hidden) = (w.body(3_000, -6_000), w.body(-3_000, -6_000));
    let (a, b) = (w.body(3_000, -3_000), w.body(-3_000, -3_000));
    for (f, leader) in [(a, seen), (b, hidden)] {
        let i = w.intent(f, "souls:follow", Some(leader), Vec::new(), 600_000_000);
        let id = w.mint.mint().expect("id");
        let shut = Shut(
            W {
                floor: w.floor,
                slots: &w.slots,
                gone: false,
            },
            hidden,
        );
        w.orders
            .accept(&mut w.c, &shut, &i, id, w.now)
            .expect("a follow");
    }
    let records: BTreeMap<Id, Audience> = w
        .orders
        .log
        .iter()
        .filter(|e| event(e).name.as_str() == ORDER)
        .map(|e| (e.envelope.node, e.envelope.audience))
        .collect();
    assert_eq!(
        records,
        BTreeMap::from([(a, Audience::Everyone), (b, Audience::Of(b))]),
        "each follow's record and who it is for"
    );
}

/// #3915: a follow ends by the rule it is accepted by, told to its own body alone: along a trail, beside its leader and at
/// an offset from it. One whose Soul sees its leader goes on, in each of the three.
#[test]
fn i3915_a_follow_ends_by_the_rule_it_is_accepted_by() {
    use replica::world_model::Audience;
    let mut w = world();
    let leader = w.body(3_000, -6_000);
    let beside = || vec![(3, Value::Uint(500_000))];
    let offset = |x| vec![(4, Value::Array(vec![Value::Uint(x), Value::Uint(0)]))];
    let kept = [
        (w.body(-3_000, -6_000), Vec::new()),
        (w.body(-3_000, -3_000), beside()),
        (w.body(5_000, -3_000), offset(1_000_000)),
    ];
    let sees = [
        (w.body(3_000, -3_000), Vec::new()),
        (w.body(0, -3_000), beside()),
        (w.body(9_000, -6_000), offset(3_000_000)),
    ];
    let mut ids = BTreeMap::new();
    for (b, place) in kept.iter().chain(&sees) {
        let i = w.intent(*b, "souls:follow", Some(leader), place.clone(), 600_000_000);
        ids.insert(*b, w.accept(&i).expect("follows"));
    }
    for _ in 0..10 {
        w.tick();
    }
    assert!(w.ends().is_empty(), "all follow: {:?}", w.ends());
    let kept = kept.map(|(b, _)| b);
    w.shut = Some((leader, BTreeSet::from(kept)));
    let at = w.orders.log.len();
    for _ in 0..10 {
        w.tick();
    }
    let end: BTreeMap<_, _> = (kept.iter())
        .map(|b| (ids[b], TARGET_GONE.to_owned()))
        .collect();
    assert_eq!(w.ends(), end);
    assert!(kept.iter().all(|b| w.orders.open(*b).is_none()));
    assert!(sees.iter().all(|(b, _)| w.orders.open(*b).is_some()));
    let told: Vec<(Id, Audience)> = w.orders.log[at..]
        .iter()
        .filter(|e| kept.contains(&e.envelope.node))
        .map(|e| (e.envelope.node, e.envelope.audience))
        .collect();
    assert_eq!(told, kept.map(|b| (b, Audience::Of(b))), "each its own end");
}

/// The ordinary fixture with the chair's way always taken (`place-way-taken`), so a head at its spot waits.
struct Taken<'a>(W<'a>);

impl Ground for Taken<'_> {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.0.passage(n, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.0.walk(an, a, bn, b)
    }
}

impl Where for Taken<'_> {
    fn toward(&self, b: Id, to: Vec3) -> Option<Vec3> {
        self.0.toward(b, to)
    }
    fn slot(&self, thing: Id) -> Option<SlotAt> {
        self.0.slot(thing)
    }
    fn way(&self, _: &Controller, _: Id, _: Id) -> Option<Refusal> {
        Some(Refusal {
            name: "place-way-taken",
            detail: "another body is in its way".into(),
        })
    }
}

/// #9056: every text an order effect logs is a name, since a world refuses a tick's whole batch of order effects for
/// one that is not (`text-not-a-name`). A head whose way is taken waits (`souls:order-waits`), and the refusal it
/// names there is a namespaced name: the bare `place-way-taken` (#9020) fails here, in `Orders::entry`'s guard.
#[test]
fn i9056_a_waiting_heads_refusal_is_logged_as_a_name() {
    let mut w = world();
    let body = w.body(0, 300);
    let source = w.intent(
        body,
        "souls:queue",
        Some(w.chair),
        vec![(1, Value::Text(name("souls:sit")))],
        10_000_000,
    );
    w.accept(&source).unwrap();
    w.orders.freed(
        &W {
            floor: w.floor,
            slots: &w.slots,
            gone: false,
        },
        w.chair,
    );
    let mut waits = None;
    for _ in 0..200 {
        assert!(w.tick_with(true).is_empty());
        waits = w
            .orders
            .log
            .iter()
            .find(|e| event(e).name.as_str() == super::WAITS)
            .cloned();
        if waits.is_some() {
            break;
        }
    }
    let waits = waits.expect("the head waits for its way");
    let reason = event(&waits).fields.get(&3);
    assert!(
        matches!(reason, Some(Value::Text(t)) if t.as_str().contains(':')),
        "{reason:?}"
    );
    assert_eq!(replica::effects::not_a_name(&waits.to_value()), None);
}

/// #9056: the guard fires. An order effect that logs a bare text (a refusal's own name, as `place-way-taken` was
/// before #9051) panics in a debug build, naming the event: a world would refuse it (rule 10, `text-not-a-name`) and
/// with it the tick's whole batch of order effects. [`i9056_a_waiting_heads_refusal_is_logged_as_a_name`] stays as
/// #9051's regression test.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "(#9056)")]
fn i9056_an_order_effect_with_a_bare_text_is_caught() {
    let mut w = world();
    let body = w.body(0, 300);
    let source = w.intent(
        body,
        "souls:queue",
        Some(w.chair),
        vec![(1, Value::Text(name("souls:sit")))],
        10_000_000,
    );
    w.accept(&source).unwrap();
    let order = w.orders.open(body).expect("an open order").clone();
    let bare = Name::new("place-way-taken").expect("a text");
    w.orders
        .write(&order, 0, super::WAITS, vec![(3, Value::Text(bare))]);
}

/// #9143: a line for a role. The act at the head is one the world does not commit, so the order names the role it
/// waits for. When the world says the role has room the head is offered the act once, with the time the offer stands
/// until, and keeps its spot; nothing is taken for it. A head that sends nothing is ended by name when the offer
/// lapses and the next is offered; one that sends the act is done, and the role is kept for it until the world sees
/// it hold the role. Each body is told its place when it joins and when it changes.
#[test]
fn i9143_the_head_of_a_line_for_a_role_is_offered_its_act_and_lapses_if_it_sends_nothing() {
    let mut w = world();
    let chair = w.chair;
    let bodies: Vec<Id> = (0..3).map(|i| w.body(-6_000 + i * 3_000, -6_000)).collect();
    let role = |most: u64| {
        vec![
            (1, Value::Text(name("eden:join_in"))),
            (2, Value::Text(name("eden:member"))),
            (3, Value::Uint(most)),
        ]
    };
    // An act the world does not commit names its role; a role is a link's name and how many it takes.
    let bare = w.intent(
        bodies[0],
        "souls:queue",
        Some(chair),
        vec![(1, Value::Text(name("eden:join_in")))],
        600_000_000,
    );
    assert!(w.accept(&bare).is_err(), "no role named");
    let half = w.intent(
        bodies[0],
        "souls:queue",
        Some(chair),
        role(1)[..2].to_vec(),
        600_000_000,
    );
    assert!(w.accept(&half).is_err(), "a role without how many");
    let mut orders = Vec::new();
    for b in &bodies {
        let i = w.intent(*b, "souls:queue", Some(chair), role(1), 600_000_000);
        orders.push(w.accept(&i).expect("waits in line"));
    }
    // One thing has one line for one role.
    let other = w.body(6_000, -6_000);
    let sitter = w.intent(
        other,
        "souls:queue",
        Some(chair),
        vec![(1, Value::Text(name("souls:sit")))],
        600_000_000,
    );
    assert_eq!(
        w.accept(&sitter).unwrap_err().name,
        "order-line-role",
        "a line to sit at a thing others wait at for a role"
    );
    assert_eq!(w.orders.role_lines().len(), 1);
    for _ in 0..40 {
        assert!(w.tick().is_empty());
    }
    let told = |w: &World, name: &str, order: Id| -> Vec<BTreeMap<u64, Value>> {
        w.orders
            .log
            .iter()
            .map(event)
            .filter(|ev| ev.name.as_str() == name && read_id(&ev.fields[&1]).ok() == Some(order))
            .map(|ev| ev.fields.clone())
            .collect()
    };
    let places = |w: &World, order: Id| -> Vec<u64> {
        told(w, super::PLACE, order)
            .iter()
            .filter_map(|f| match f.get(&2) {
                Some(Value::Uint(n)) => Some(*n),
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        orders.iter().map(|o| places(&w, *o)).collect::<Vec<_>>(),
        [[1], [2], [3]],
        "each is told its place once"
    );
    assert!(told(&w, TAKE, orders[0]).is_empty(), "no room, no offer");

    // The role has room: the head is offered its act, once, and nothing is taken for it.
    let free = |w: &mut World| {
        w.orders.freed(
            &W {
                floor: w.floor,
                slots: &w.slots,
                gone: false,
            },
            chair,
        );
    };
    free(&mut w);
    let offered_at = w.now;
    for _ in 0..40 {
        assert!(w.tick().is_empty(), "the world commits nothing");
    }
    let offer = told(&w, TAKE, orders[0]);
    assert_eq!(offer.len(), 1, "offered once: {offer:?}");
    assert_eq!(offer[0].get(&3), Some(&Value::Text(name("eden:join_in"))));
    let Some(Value::Uint(until)) = offer[0].get(&5) else {
        panic!("the offer says until when: {offer:?}");
    };
    let until = Micros::try_from(*until).unwrap();
    assert!(
        until >= offered_at + super::OFFER && until <= offered_at + super::OFFER + 100_000,
        "it stands 20 s: offered at {offered_at}, until {until}"
    );
    assert!(w.orders.offered(bodies[0], chair));
    assert!(!w.orders.offered(bodies[1], chair));
    assert!(w.orders.open(bodies[0]).is_some(), "the head still waits");

    // The head sends nothing: at the offer's end it is out, by name, and the next is offered.
    while w.now < until + 100_000 {
        assert!(w.tick().is_empty());
    }
    assert_eq!(
        w.ends().get(&orders[0]).map(String::as_str),
        Some(super::LAPSED)
    );
    assert_eq!(w.orders.line(chair), bodies[1..]);
    assert_eq!(places(&w, orders[1]), [2, 1], "told it is first");
    assert_eq!(places(&w, orders[2]), [3, 2]);
    assert_eq!(told(&w, TAKE, orders[1]).len(), 1, "the next is offered");

    // The next sends its act: its order is done and the role kept for it; the last is not offered meanwhile.
    let world = W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    };
    assert!(!w.orders.took(&mut w.c, &world, bodies[2], chair, w.now));
    assert!(w.orders.took(&mut w.c, &world, bodies[1], chair, w.now));
    assert_eq!(w.ends().get(&orders[1]).map(String::as_str), Some(DONE));
    assert_eq!(w.orders.taker(chair).map(|t| t.0), Some(bodies[1]));
    for _ in 0..40 {
        assert!(w.tick().is_empty());
    }
    assert_eq!(places(&w, orders[2]), [3, 2, 1]);
    assert!(
        told(&w, TAKE, orders[2]).is_empty(),
        "not offered while the one before it takes the role"
    );
    // The world sees it hold the role, and that the role still has room (it takes more than one here).
    w.orders.settled(chair);
    for _ in 0..4 {
        assert!(w.tick().is_empty());
    }
    assert_eq!(
        told(&w, TAKE, orders[2]).len(),
        1,
        "then the last is offered"
    );
    // The role is taken again before it answers: its offer is withdrawn, and made anew when there is room.
    let world = W {
        floor: w.floor,
        slots: &w.slots,
        gone: false,
    };
    w.orders.taken(&world, chair);
    assert!(!w.orders.offered(bodies[2], chair));
    let end = w.now + super::OFFER + 2_000_000;
    while w.now < end {
        assert!(w.tick().is_empty());
    }
    assert!(
        w.orders.open(bodies[2]).is_some(),
        "it does not lapse while there is no room"
    );
    free(&mut w);
    for _ in 0..4 {
        assert!(w.tick().is_empty());
    }
    assert_eq!(told(&w, TAKE, orders[2]).len(), 2, "offered again");
}
