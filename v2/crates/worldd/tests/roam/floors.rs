//! #10179: the same things on a building's floors, on the test world's hall and its building of two storeys and a roof,
//! which stands turned 33 degrees: they live where they were put, and make way for who is on their floor alone.

use super::*;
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

/// The roof taken from under one that lives on it: it stands from that tick on. Given back, it goes on.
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
    let (_, effects) = w.build(vec![set(Value::Array(Vec::new()))]);
    println!(
        "still a floor: {}",
        w.bodies.town.surfaces.contains_key(&roof)
    );
    w.tick(&effects);
    let was = w.at(id);
    for _ in 0..90 * M / TICK {
        w.tick(&[]);
        let gone = dist(flat(was), flat(w.at(id)));
        assert!(
            gone <= 400_000,
            "{gone} um from where the roof was taken away"
        );
    }
    assert_eq!(w.walk(id).map_or(1, |m| m.roam.walk().places.len()), 1);
    let (_, effects) = w.build(vec![set(had)]);
    w.tick(&effects);
    assert_eq!(w.settle(), 2, "it goes on");
    let m = w.walk(id).expect("a walk");
    walks_well(&w, id, &m, w.now, 600);
    assert_eq!(
        w.field(other, F_ROAM),
        kept,
        "the one a storey below never minded"
    );
}
