//! #10179: the same things on a building's floors, on the test world's hall and its building of two storeys and a roof,
//! which stands turned 33 degrees: they live where they were put, and make way for who is on their floor alone.

use super::*;
use replica::effects::{Cause, Envelope, Rest, TransferRec};
use replica::schedule::F_COURSE;
use replica::schedule::course::{Course, Going, Shape, Station};
use sim::ground::scene::F_SURFACES;

/// A small one or a large one in each of `at`: its parent and the place there, µm.
fn put(w: &mut W, at: &[(&str, bool, [i64; 3])]) -> Vec<Id> {
    let mut out = Vec::new();
    for (parent, is_large, p) in at {
        let bytes = if *is_large { large() } else { small() };
        let kind = defined::read(&bytes, &|_| false).expect("a record").full;
        let mut op = w.place(1, &kind, Vec3::new(p[0], p[1], p[2]));
        let on = w.nodes[*parent];
        if let Op::Place { parent, .. } = &mut op {
            *parent = Ref::Node(on);
        }
        let id = w.edit(vec![op]).expect("placed")[&1];
        w.things.insert(id, if *is_large { LARGE } else { SMALL });
        out.push(id);
    }
    out
}

const UP: i64 = 3 * M;

/// One in each of three rooms below, two above, one on the roof, and a small and a large one in the hall before the seats.
fn at_home(w: &mut W) -> Vec<Id> {
    let all = [
        ("building/floor-0", false, [500_000, 0, 3_000_000]),
        ("building/floor-0", false, [500_000, 0, -3_000_000]),
        ("building/floor-0", true, [5_500_000, 0, 0]),
        ("building/floor-1", false, [5_000_000, UP, 3_000_000]),
        ("building/floor-1", false, [2_000_000, UP, -3_500_000]),
        ("building/floor-2", true, [0, 2 * UP, 0]),
        ("hall/floor-0", false, [-6_000_000, 0, -14_000_000]),
        ("hall/floor-0", true, [6_000_000, 0, -14_000_000]),
    ];
    put(w, &all)
}

/// `body` put on `floor` at `p` of its frame, standing.
fn somebody(w: &mut W, n: u64, floor: &str, p: [i64; 2]) -> Id {
    let id = Id::new(Scope([0x5e; 16]), n).expect("an id");
    let node = w.nodes[floor];
    let frame = Frame { node, slot: None };
    let at = Vec3::new(p[0], 0, p[1]);
    let body = w.bodies.town.surfaces[&node].place(id, frame, at, Quat::IDENTITY);
    let body = body.expect("on the floor");
    w.bodies.add_body(humanoid(), body).expect("a body");
    id
}

/// `p` of `floor`'s frame, in the ground's.
fn outside(w: &W, floor: &str, p: [i64; 2]) -> [i64; 2] {
    let tree = w.live.tree();
    let of = |id: Id| tree.handle(id).expect("a node");
    let x = sim::ground::scene::xform_to(tree, of(w.nodes[floor]), of(w.ground));
    flat(
        x.expect("on the ground")
            .point(Vec3::new(p[0], 0, p[1]))
            .expect("near"),
    )
}

#[test]
fn they_live_on_the_floor_they_were_put_on() {
    let mut w = W::new(0, 0);
    let ids = at_home(&mut w);
    assert_eq!(w.settle(), ids.len(), "all have somewhere to go");
    for id in &ids {
        let m = w.walk(*id).expect("a walk");
        walks_well(&w, *id, &m, w.now, 3_600);
    }
    let was: Vec<_> = ids.iter().map(|id| w.field(*id, F_ROAM)).collect();
    let written: usize = (0..1_200 * M / TICK).map(|_| w.tick(&[]).0).sum();
    assert_eq!(written, 0, "alone they write nothing");
    // A start goes on where they are.
    w.roaming = Roaming::default();
    let written: usize = (0..60 * M / TICK).map(|_| w.tick(&[]).0).sum();
    assert_eq!(written, 0, "a start writes nothing");
    let now: Vec<_> = ids.iter().map(|id| w.field(*id, F_ROAM)).collect();
    assert_eq!(was, now);
}

/// The hall lowered 2.26 m into the ground and put elsewhere, the building too: where they walk is kept in the building's
/// frame, so nothing is written, and it is on the floor where that now is.
#[test]
fn a_building_put_elsewhere_takes_them_with_it() {
    let mut w = W::new(0, 0);
    let ids = at_home(&mut w);
    w.settle();
    let was: Vec<_> = ids.iter().map(|id| w.field(*id, F_ROAM)).collect();
    let spot = |w: &W, name: &str, by: Vec3| {
        let tree = w.live.tree();
        let n = tree.node(tree.handle(w.nodes[name]).expect("a node"));
        let place = n.expect("a node").place().expect("placed");
        let position = place.position.plus(by).expect("near");
        Op::Move {
            node: Ref::Node(w.nodes[name]),
            at: Spot {
                slot: None,
                position,
                orientation: place.orientation,
                support: Support::None,
            },
        }
    };
    let ops = vec![
        spot(&w, "hall", Vec3::new(2 * M, -2_260_000, 0)),
        spot(&w, "building", Vec3::new(-3 * M, 500_000, M)),
    ];
    let (_, effects) = w.build(ops);
    let mut written = w.tick(&effects).0;
    written += (0..120 * M / TICK).map(|_| w.tick(&[]).0).sum::<usize>();
    let now: Vec<_> = ids.iter().map(|id| w.field(*id, F_ROAM)).collect();
    println!("{written} written after both were put elsewhere");
    assert_eq!(was, now, "each goes on with its walk");
    assert_eq!(written, 0);
    for id in &ids {
        let m = w.walk(*id).expect("a walk");
        walks_well(&w, *id, &m, w.now, 900);
    }
}

/// Boxes put in the rooms where they walk: none goes into one, and those that have the room for it go on.
#[test]
fn what_is_put_in_a_room_stops_it_until_it_has_another_way() {
    let mut w = W::new(0, 0);
    let ids = at_home(&mut w);
    w.settle();
    let (mut ops, mut boxes) = (Vec::new(), Vec::new());
    for (k, id) in ids.iter().enumerate() {
        let m = w.walk(*id).expect("a walk");
        let on = |t: i64| m.at(w.now + t).at;
        let here = on(0);
        let next = (1..900).map(|t| on(t * M / 10));
        let next = next.map(|p| (dist(flat(p), flat(here)), p));
        let Some((_, p)) = next.into_iter().find(|(far, _)| *far > 700_000) else {
            continue;
        };
        let half = [250_000, 250_000];
        let floor = w.floor(*id).0;
        let mut op = w.boxed(k as u64 + 1, p, half, [0, M]);
        if let Op::Place { parent, .. } = &mut op {
            *parent = Ref::Node(floor);
        }
        ops.push(op);
        boxes.push((
            floor,
            [p.x - half[0], p.z - half[1], p.x + half[0], p.z + half[1]],
        ));
    }
    println!("{} boxes for {} things", boxes.len(), ids.len());
    assert!(boxes.len() >= 5);
    let (_, effects) = w.build(ops);
    for k in 0..240 * M / TICK {
        w.tick(if k == 0 { &effects } else { &[] });
        for id in &ids {
            let floor = w.floor(*id).0;
            let at = w.at(*id);
            for (_, b) in boxes.iter().filter(|(on, _)| *on == floor) {
                assert!(inside(at, b) <= 0, "{id:?} went into {b:?} at {at:?}");
            }
        }
    }
    println!("{} of {} have somewhere to go", w.moves(), ids.len());
    assert!(w.moves() >= 6);
    for id in &ids {
        let m = w.walk(*id).expect("a walk");
        walks_well(&w, *id, &m, w.now, 900);
    }
}

/// One alone by the east wall of `floor`, and people wherever it goes, but on the `others` and right outside its wall: it
/// goes on as if alone.
fn none_in_its_way(floor: &str, at: [i64; 3], others: [&str; 2]) {
    let mut w = W::new(0, 0);
    let id = put(&mut w, &[(floor, false, at)])[0];
    w.settle();
    let was = w.field(id, F_ROAM).expect("a walk");
    let mut about = Vec::new();
    for p in w.walk(id).expect("a walk").roam.walk().places.clone() {
        about.extend(others.map(|on| (on, flat(p))));
    }
    // Along the outside of the wall, half a metre from it.
    about.extend((-4..=4).map(|k| ("ground", outside(&w, floor, [8_600_000, k * M]))));
    let mut stood = 0;
    for (on, p) in about {
        if w.stands_on(w.nodes[on], p).is_some() {
            stood += 1;
            somebody(&mut w, stood, on, p);
        }
    }
    println!("{floor}: {stood} people about, none on its floor");
    assert!(stood >= 12);
    let written: usize = (0..600 * M / TICK).map(|_| w.tick(&[]).0).sum();
    assert_eq!(written, 0, "none of them is in its way");
    assert_eq!(was, w.field(id, F_ROAM).expect("a walk"));
}

#[test]
fn who_is_on_another_floor_or_outside_is_none_in_its_way() {
    let above = [5_000_000, UP, 3_000_000];
    none_in_its_way(
        "building/floor-1",
        above,
        ["building/floor-0", "building/floor-2"],
    );
    let below = [6_800_000, 0, 2_500_000];
    none_in_its_way(
        "building/floor-0",
        below,
        ["building/floor-1", "building/floor-2"],
    );
}

/// Somebody walks in at the hall's door, from 12 m outside, to where one that lives behind it will be, again and again. Until they are
/// on its floor nothing is written; then it makes way as on the open ground.
#[test]
fn it_makes_way_for_one_who_comes_in() {
    let mut w = W::new(0, 0);
    let id = put(&mut w, &[("hall/floor-0", false, [0, 0, -16_500_000])])[0];
    w.settle();
    let hall = w.nodes["hall/floor-0"];
    let out = outside(&w, "hall/floor-0", [0, -32_000_000]);
    let who = somebody(&mut w, 1, "ground", out);
    let mut acts = Minter::new(Scope([0x33; 16]));
    let home = w.home(id);
    let (mut soon, mut overlap) = (Vec::new(), i64::MIN);
    for round in 0..12 {
        for inward in [true, false] {
            let (node, point) = if inward {
                // Where it is when they get there, at 1.35 m a second.
                let m = w.walk(id).expect("a walk");
                let door = [home.x, -32_000_000];
                let there = |t: &i64| dist(door, flat(m.at(w.now + t * M).at)) <= t * 1_350_000;
                let t = (1..60).find(there).expect("within a minute");
                (hall, m.at(w.now + t * M).at)
            } else {
                (w.ground, Vec3::new(out[0], 0, out[1]))
            };
            let asked = Asked {
                body: who,
                actor: Actor::Soul(who),
                ask: Ask::Walk {
                    node,
                    point: Some(point),
                    gait: None,
                },
                fallbacks: Vec::new(),
            };
            w.bodies.agent_acted(who, w.now);
            let act = acts.mint().expect("an id");
            let answers = w.bodies.start(vec![(act, asked)]);
            assert!(answers.iter().all(|(_, r)| r.is_ok()), "{answers:?}");
            let (mut entered, mut bowed) = (None, None);
            let begun = w.now;
            loop {
                let (n, ended) = w.tick(&[]);
                let body = w.bodies.runner.controller.body(who).expect("there");
                let inside = body.pose.frame.node == hall;
                let gap = dist(flat(body.pose.position), flat(w.at(id))) - ROOM - SMALL;
                if inside {
                    overlap = overlap.max(-gap);
                    entered = entered.or(Some((w.now, gap)));
                }
                if n > 0 && inward {
                    assert!(inside, "round {round}: written before they were in");
                    bowed = bowed.or(Some((w.now, gap)));
                }
                if ended.iter().any(|(e, _)| *e == act) {
                    break;
                }
                assert!(w.now - begun < 60 * M, "round {round}: still on the way");
            }
            if inward {
                let (at, gap) = entered.expect("they came in");
                let after = bowed.map(|(t, g)| ((t - at) / 1_000, g / 1_000));
                println!(
                    "round {round}: in at {} mm from it; written {after:?} (ms, mm)",
                    gap / 1_000
                );
                soon.extend(after);
            }
            // They stay a while, longer each time, so that it is somewhere else as they come again.
            for _ in 0..(20 + 3 * round) * M / TICK {
                w.tick(&[]);
            }
        }
    }
    println!("their rooms overlapped by {} mm at most", overlap / 1_000);
    // On the open ground too it looks up every quarter of a second while somebody is near.
    assert_eq!(soon.len(), 12, "it minded each of them");
    assert!(soon.iter().all(|(ms, _)| *ms <= 1_000), "{soon:?}");
    assert!(overlap <= 0, "nobody walked into it");
}

/// Ticks on until `id` walks at least 1.5 m from its home, so that where it stops is not its home: where it then is.
fn far_out(w: &mut W, id: Id) -> Vec3 {
    let home = flat(w.home(id));
    for _ in 0..1_200 * M / TICK {
        w.tick(&[]);
        let goes = w.walk(id).is_some_and(|m| m.at(w.now).speed > 200_000);
        if goes && dist(home, flat(w.at(id))) >= 1_500_000 {
            return w.at(id);
        }
    }
    panic!("{id:?} never goes 1.5 m from its home");
}

/// What its node says of why it has nowhere to go.
fn why(w: &W, id: Id) -> Option<Value> {
    match w.field(id, F_ROAM_NOW)? {
        Value::Map(m) => m.get(&WHY).cloned(),
        _ => None,
    }
}

/// `effects` leave `id`, last at `was`, no floor to live on: from that tick on it stands there, its node says why once, and a
/// start changes nothing of it.
fn stands_there(w: &mut W, id: Id, was: Vec3, effects: &[Effect]) {
    let mut written = w.tick(effects).0;
    let at = w.at(id);
    let gone = dist(flat(was), flat(at));
    println!(
        "{gone} um in the tick its floor went, {} um from its home",
        dist(flat(at), flat(w.home(id)))
    );
    // No farther than it goes in a tick.
    assert!(gone <= 40_000, "it was at {was:?} and is at {at:?}");
    let said = Some(Value::Text(Name::new(NO_GROUND).expect("a name")));
    for half in 0..2 {
        for _ in 0..90 * M / TICK {
            written += w.tick(&[]).0;
            assert_eq!(w.at(id), at, "it stands");
        }
        assert_eq!(why(w, id), said, "its node says why");
        assert_eq!(written, 1, "said once ({half})");
        w.roaming = Roaming::default();
    }
}

/// It goes on from where it stood, and its node says nothing more of why.
fn goes_on_from(w: &mut W, id: Id, at: Vec3, effects: &[Effect]) {
    w.tick(effects);
    assert_eq!(w.at(id), at);
    w.settle();
    let m = w.walk(id).expect("a walk");
    assert!(m.roam.walk().places.len() > 1, "it goes on");
    assert_eq!(why(w, id), None);
    walks_well(w, id, &m, w.now, 600);
}

/// The roof taken from under one that walks on it, in a building that stands turned: it stands from that tick on. Given
/// back, it goes on.
#[test]
fn a_floor_that_is_gone_carries_none_and_one_given_back_does_again() {
    let mut w = W::new(0, 0);
    let id = put(&mut w, &[("building/floor-2", true, [0, 2 * UP, 0])])[0];
    let other = put(
        &mut w,
        &[("building/floor-1", false, [5_000_000, UP, 3_000_000])],
    )[0];
    assert_eq!(w.settle(), 2);
    let roof = w.nodes["building/floor-2"];
    let had = w.field(roof, F_SURFACES).expect("its surfaces");
    let set = |to: Value| Op::Set {
        node: Ref::Node(roof),
        field: F_SURFACES,
        to,
    };
    let kept = w.field(other, F_ROAM);
    let was = far_out(&mut w, id);
    let (_, effects) = w.build(vec![set(Value::Array(Vec::new()))]);
    assert!(!w.bodies.town.surfaces.contains_key(&roof));
    stands_there(&mut w, id, was, &effects);
    let at = w.at(id);
    let (_, effects) = w.build(vec![set(had)]);
    goes_on_from(&mut w, id, at, &effects);
    assert_eq!(
        w.field(other, F_ROAM),
        kept,
        "the one a storey below never minded"
    );
}

/// `node` from where it is 20 m to the side and back, a minute at each end.
fn there_and_back(w: &W, node: Id) -> Value {
    let tree = w.live.tree();
    let n = tree.node(tree.handle(node).expect("a node"));
    let here = n.expect("a node").place().expect("placed").position;
    let stop = |x: i64| Station {
        at: Vec3::new(here.x + x, here.y, here.z),
        dwell: 60 * M,
    };
    let course = Course {
        stations: vec![stop(0), stop(20 * M)],
        shape: Shape::ThereAndBack,
        speed: M,
        t0: w.now,
        within: 90 * M,
        going: Going::default(),
    };
    course.to_value()
}

/// `node` given the course `to`; an empty map ends the one it is on, as the world ends one.
fn course(node: Id, to: Value) -> Op {
    Op::Set {
        node: Ref::Node(node),
        field: F_COURSE,
        to,
    }
}

/// The building sets out on a course: what lives in it stands where it is, and so does one put there now. The course over, both
/// walk.
#[test]
fn on_a_thing_under_way_they_stand_and_after_it_they_go_on() {
    let mut w = W::new(0, 0);
    let above = [5_000_000, UP, 3_000_000];
    let id = put(&mut w, &[("building/floor-1", false, above)])[0];
    assert_eq!(w.settle(), 1);
    let building = w.nodes["building"];
    let was = far_out(&mut w, id);
    let set_out = course(building, there_and_back(&w, building));
    let done = w.commits(vec![set_out]).expect("on a course");
    stands_there(&mut w, id, was, &done.part.effects);
    let at = w.at(id);
    let late = put(
        &mut w,
        &[("building/floor-1", false, [2_000_000, UP, -3_500_000])],
    )[0];
    // The world is told of it as of any other: a start finds it.
    w.roaming = Roaming::default();
    w.tick(&[]);
    assert_eq!((w.walk(late), w.at(late)), (None, w.home(late)));
    assert_eq!(why(&w, late), why(&w, id));
    let ends = course(building, Value::Map(BTreeMap::new()));
    let done = w.commits(vec![ends]).expect("its end");
    goes_on_from(&mut w, id, at, &done.part.effects);
    assert!(w.walk(late).is_some_and(|m| m.roam.walk().places.len() > 1));
}

/// The floor let down by 0.4 m under it, where it is and no longer near enough: it stands at its height, says why, and goes on
/// once the floor is back.
#[test]
fn a_floor_let_down_under_it_leaves_it_and_it_says_so() {
    let mut w = W::new(0, 0);
    let id = put(&mut w, &[("building/floor-2", true, [0, 2 * UP, 0])])[0];
    assert_eq!(w.settle(), 1);
    let roof = w.nodes["building/floor-2"];
    let had = w.field(roof, F_SURFACES).expect("its surfaces");
    let low = {
        let Value::Array(rows) = &had else {
            panic!("its surfaces: {had:?}")
        };
        let row = |r: &Value| match r {
            Value::Array(r) => match &r[..] {
                [Value::Uint(y), ring] => Value::Array(vec![Value::Uint(y - 400), ring.clone()]),
                other => panic!("a surface: {other:?}"),
            },
            other => panic!("a surface: {other:?}"),
        };
        Value::Array(rows.iter().map(row).collect())
    };
    let set = |to: Value| Op::Set {
        node: Ref::Node(roof),
        field: F_SURFACES,
        to,
    };
    let was = far_out(&mut w, id);
    let (_, effects) = w.build(vec![set(low)]);
    w.tick(&effects);
    let at = w.at(id);
    assert!(dist(flat(was), flat(at)) <= 150_000, "{was:?} {at:?}");
    for _ in 0..90 * M / TICK {
        w.tick(&[]);
    }
    assert!(
        dist(flat(at), flat(w.at(id))) <= 300_000,
        "it glides to a stand"
    );
    assert!(why(&w, id).is_some(), "its node says why");
    let at = w.at(id);
    let (_, effects) = w.build(vec![set(had)]);
    goes_on_from(&mut w, id, at, &effects);
}

/// The plot it stands on turned, on the open ground: it stands where that takes it. Turned back, it goes on.
#[test]
fn a_plot_that_is_turned_carries_none() {
    let mut w = W::new(0, 0);
    let home = (0..)
        .map(|k| [some(k, 1, -25 * M, 25 * M), some(k, 2, -25 * M, 25 * M)])
        .find_map(|p| w.stands(p).map(|y| Vec3::new(p[0], y, p[1])))
        .expect("a place");
    // A thing that is no floor and has no boxes.
    let op = w.place(1, w.solid.as_str(), home);
    let plot = w.edit(vec![op]).expect("placed")[&1];
    w.nodes.insert("plot".into(), plot);
    let id = put(&mut w, &[("plot", false, [M, 0, M])])[0];
    w.settle();
    let was = far_out(&mut w, id);
    let turn = |orientation: Quat| Op::Move {
        node: Ref::Node(plot),
        at: Spot {
            slot: None,
            position: home,
            orientation,
            support: Support::None,
        },
    };
    let turned = Quat::from_yaw_mdeg(30_000).expect("a turn");
    let done = w.commits(vec![turn(turned)]).expect("turned");
    stands_there(&mut w, id, was, &done.part.effects);
    let at = w.at(id);
    let done = w.commits(vec![turn(Quat::IDENTITY)]).expect("turned back");
    goes_on_from(&mut w, id, at, &done.part.effects);
    // And as the plot sets out, which is no floor itself: the ground it lay on is not its own any more.
    let was = far_out(&mut w, id);
    let set_out = course(plot, there_and_back(&w, plot));
    let done = w.commits(vec![set_out]).expect("on a course");
    stands_there(&mut w, id, was, &done.part.effects);
    let at = w.at(id);
    let ends = course(plot, Value::Map(BTreeMap::new()));
    let done = w.commits(vec![ends]).expect("its end");
    goes_on_from(&mut w, id, at, &done.part.effects);
}

/// `id` carried to another parent and put down at `to` of it, as the world records that: it leaves and arrives.
fn carried(w: &mut W, id: Id, on: Id, to: Vec3) -> Vec<Effect> {
    let header = w.live.header();
    let transfer = Id::new(Scope([0x71; 16]), 1).expect("an id");
    let at = Spot {
        slot: None,
        position: to,
        orientation: Quat::IDENTITY,
        support: Support::None,
    };
    let leave = TransferRec::Leave {
        transfer,
        node: id,
        lineage: header.lineage,
        zone: header.zone,
        pose: at.pose(on),
    };
    let arrive = TransferRec::Arrive {
        transfer,
        carried: Vec::new(),
    };
    let effect = |(node, t): (Id, TransferRec)| Effect {
        envelope: Envelope {
            sequence: 0,
            at: w.now,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Rec::Transfer(t),
        events: None,
        rest: Rest::new(),
    };
    let effects: Vec<Effect> = [(id, leave), (on, arrive)].map(effect).into();
    w.write(effects.clone()).expect("carried there");
    effects
}

/// One that walks on the open ground, carried onto a plot: it is there in that tick, and walks from there.
#[test]
fn one_carried_to_another_parent_is_there() {
    let mut w = W::new(0, 0);
    let mut places = (0..)
        .map(|k| [some(k, 1, -25 * M, 25 * M), some(k, 2, -25 * M, 25 * M)])
        .filter_map(|p| w.stands(p).map(|y| Vec3::new(p[0], y, p[1])))
        .take(200)
        .collect::<Vec<_>>()
        .into_iter();
    let first = places.next().expect("a place");
    let near = |p: &Vec3| dist(flat(first), flat(*p));
    let plot_at = places
        .find(|p| (2 * M..5 * M).contains(&near(p)))
        .expect("a place near");
    let op = w.place(1, w.solid.as_str(), plot_at);
    let plot = w.edit(vec![op]).expect("placed")[&1];
    let id = put(&mut w, &[("ground", false, [first.x, first.y, first.z])])[0];
    assert_eq!(w.settle(), 1);
    far_out(&mut w, id);
    let effects = carried(&mut w, id, plot, Vec3::ZERO);
    w.tick(&effects);
    assert_eq!(w.at(id), Vec3::ZERO, "it is where it was put");
    w.settle();
    let m = w.walk(id).expect("a walk");
    assert!(m.roam.walk().places.len() > 1, "it walks there");
    walks_well(&w, id, &m, w.now, 600);
}

/// One that stands for want of a floor, put elsewhere: it is there in that tick, whether it is known from the ticks before or
/// this is the first after a start. Where there is no floor either it says so and stays; on the floor below it walks.
#[test]
fn one_that_lost_its_floor_is_where_it_is_put() {
    for (below, ticks) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
        let mut w = W::new(0, 0);
        let id = put(
            &mut w,
            &[("building/floor-2", false, [2 * M, 2 * UP, -2 * M])],
        )[0];
        assert_eq!(w.settle(), 1);
        let (roof, floor) = (w.nodes["building/floor-2"], w.nodes["building/floor-1"]);
        let had = w.field(roof, F_SURFACES).expect("its surfaces");
        let set = |to: Value| Op::Set {
            node: Ref::Node(roof),
            field: F_SURFACES,
            to,
        };
        let was = far_out(&mut w, id);
        let (_, effects) = w.build(vec![set(Value::Array(Vec::new()))]);
        // Its last tick is one before a start.
        stands_there(&mut w, id, was, &effects);
        for _ in 0..ticks {
            w.tick(&[]);
        }
        let home = w.home(id);
        let to = match below {
            true => Vec3::new(2 * M, UP, -3_500_000),
            false => Vec3::new(home.x + 1_200_000, home.y, home.z + 1_600_000),
        };
        // Near enough to where it stands for its walk to be taken for one round the new place.
        assert!(dist(flat(w.at(id)), flat(to)) <= 6_400_000);
        let effects = match below {
            true => carried(&mut w, id, floor, to),
            false => {
                let done = w.commits(vec![to_place(id, to)]).expect("moved");
                done.part.effects.clone()
            }
        };
        w.tick(&effects);
        assert_eq!(w.at(id), to, "it is where it was put");
        if below {
            for _ in 0..5 * M / TICK {
                w.tick(&[]);
            }
            let m = w.walk(id).expect("a walk");
            assert!(m.roam.walk().places.len() > 1, "it walks there");
            assert_eq!(why(&w, id), None);
            walks_well(&w, id, &m, w.now, 600);
            continue;
        }
        let said = Some(Value::Text(Name::new(NO_GROUND).expect("a name")));
        assert_eq!((w.walk(id), why(&w, id)), (None, said));
        for _ in 0..90 * M / TICK {
            assert_eq!(w.tick(&[]).0, 0, "said once");
        }
        let (_, effects) = w.build(vec![set(had)]);
        goes_on_from(&mut w, id, to, &effects);
    }
}

/// What they cost upstairs, with people on the ground below and round the building, who may come up at any time: twelve in a
/// building, with nobody, 8 and 200 about. As `what_they_cost`, which has them on the open ground.
#[test]
#[ignore = "a measurement"]
fn what_they_cost_upstairs() {
    println!("things people   mean us  most us a tick   records an hour");
    for (crowd, for_min) in [(0u64, 20), (8, 20), (200, 5)] {
        let mut w = W::new(0, 0);
        let on = |k: i64| {
            (
                "building/floor-1",
                false,
                [some(k, 1, -6 * M, 6 * M), UP, some(k, 2, -4 * M, 4 * M)],
            )
        };
        let ids = put(&mut w, &(0..12).map(on).collect::<Vec<_>>());
        let homes: Vec<[i64; 2]> = ids.iter().map(|id| w.home(*id)).map(flat).collect();
        let round = homes[0];
        for k in 0..crowd {
            let at = (0..).find_map(|n| {
                let p = [
                    some(k as i64 * 1_000 + n, 5, -20 * M, 20 * M),
                    some(k as i64 * 1_000 + n, 6, -20 * M, 20 * M),
                ];
                let p = outside(&w, "building/floor-1", [round[0] + p[0], round[1] + p[1]]);
                w.stands(p).map(|_| p)
            });
            somebody(&mut w, k + 1, "ground", at.expect("a place"));
        }
        let goes = w.settle();
        w.cost = Cost::default();
        for _ in 0..for_min * 60 * M / TICK {
            w.tick(&[]);
        }
        let Cost {
            ticks,
            ns,
            most,
            records,
            ..
        } = w.cost;
        println!(
            "{goes:6} {crowd:6} {:9.2} {:8.1} {:18}",
            ns as f64 / 1_000.0 / f64::from(ticks),
            most as f64 / 1_000.0,
            records * 60 / u64::try_from(for_min).unwrap()
        );
    }
}
