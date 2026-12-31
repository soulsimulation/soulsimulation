use super::*;

const M: i64 = 1_000_000;

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).expect("a small counter")
}

fn humanoid() -> Family {
    let leg = |n: &str| replica::bodies::Resource {
        name: Name::new(n).expect("a fixed name"),
        class: Class::Locomotion,
        slot: None,
    };
    Family {
        name: Name::new("souls:humanoid").expect("a fixed name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    }
}

/// N2's test world with standard bodies at rest where given (µm on the ground), and its ground.
fn world(at: &[(Id, Vec3)]) -> (Bodies, Id) {
    let (town, ground) = crate::testbodies::town().expect("the test world");
    let placed: Vec<Moved> = at
        .iter()
        .map(|(b, p)| {
            town.surfaces[&ground]
                .place(
                    *b,
                    Frame {
                        node: ground,
                        slot: None,
                    },
                    *p,
                    Quat::IDENTITY,
                )
                .expect("placed")
        })
        .collect();
    let mut bodies = Bodies::new(town, 50_000).expect("the bodies");
    for m in placed {
        bodies.add_body(humanoid(), m).expect("added");
    }
    (bodies, ground)
}

/// #8746: a bare sit out of reach says who is in the way and where to stand; a body the asker may not see is
/// "somebody", by the closed kinds' one rule, and the place to stand is said all the same.
#[test]
fn i8746_a_bare_sit_out_of_reach_names_a_hidden_body_in_its_way_as_somebody() {
    const CHAIR: &str = include_str!("../../../replica/fixtures/seats/chair.diag");
    let shut = replica::rules::json::parse(r#"{"closed": {"audience": {"rule": "owner"}}}"#)
        .expect("JSON");
    for hidden in [false, true] {
        let (town, ground) = crate::testbodies::town().expect("the test world");
        // The one in the way goes by the id of a node on the ground, so the closed kinds' rule finds what it is in.
        let on = town.tree.children(town.tree.handle(ground).unwrap());
        let by = town.tree.node(on.unwrap()[0]).unwrap().id();
        let kind = town.tree.node(town.tree.handle(ground).unwrap()).unwrap();
        let kind = kind.kind().as_str().split('@').next().unwrap().to_owned();
        let (body, chair, ask) = (id(2), id(3), id(4));
        let z = 30 * M;
        let (mut b, _) = world(&[
            (body, Vec3::new(0, 0, z + 3 * M)),
            (by, Vec3::new(0, 0, z + 3 * M / 2)),
        ]);
        if hidden {
            b.closed = Arc::new(crate::closed::Closed::of(&[(kind, shut.clone())]));
        }
        let place = replica::effects::fixture_bytes(CHAIR).expect("bytes");
        let place = replica::encode::decode(&place).expect("decodes").value;
        let at = PlaceAt {
            thing: chair,
            place: replica::moves::Place::from_value(&place).expect("the chair's place"),
            point: Vec3::new(0, 450_000, z),
            facing: Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        };
        let slot = at.place.slot;
        let stand = at.walk_end().expect("a stand point");
        b.add_place(at).expect("added");
        // As the planner answers for a body whose walk to its place ended short: 2.7 m to its stand point.
        let sit = Waiting {
            id: ask,
            actor: Actor::Soul(body),
            body,
            place: Some(chair),
            stance: Some(Stance::Sit),
        };
        b.approach.insert(ask, sit);
        b.reached
            .insert((body, chair, slot, ask), [3 * M, 27 * M / 10]);
        b.waiting.push(sit);
        let out = b.commit_waiting(None);
        let [(_, Err(r))] = out.as_slice() else {
            panic!("one refusal: {out:?}")
        };
        println!("#8746 hidden {hidden}: {}: {}", r.name, r.detail);
        assert_eq!(r.name, "out-of-reach");
        let who = if hidden {
            "somebody".to_owned()
        } else {
            replica::world_model::show(by)
        };
        let next = format!(
            "; {who} is in the way; next: ask it to move, or wait until it has, then stand at ({}, {}) mm and ask \
             again",
            stand.x / 1000,
            stand.z / 1000
        );
        assert!(r.detail.ends_with(&next), "{r}");
        assert_eq!(
            r.detail.contains(&replica::world_model::show(by)),
            !hidden,
            "{r}"
        );
    }
}

#[test]
fn a_seated_holder_keeps_a_nearby_target_or_grant_and_any_successor() {
    let (parent, body, join) = (id(100), id(2), id(102));
    let at = Vec3::new(0, 0, 30 * M);
    let (mut b, ground) = world(&[(body, at)]);
    let near = Vec3::new(ON_PLACE, 0, at.z);
    let far = Vec3::new(3 * M, 0, at.z);
    for (to, grant) in [(near, far), (far, near), (far, far)] {
        let goal = b.goal(None, body, ground, Some(to)).unwrap();
        b.runner.asks.insert(body, (goal, join));
        b.runner.granted.insert(body, grant);
        b.runner.places_of([(join, parent)]);
        b.release_vacated_pickup(parent, body, id(103));
        b.release_vacated_pickup(id(101), body, join);
        assert_eq!(b.runner.granted.get(&body), Some(&grant));
        b.release_vacated_pickup(parent, body, join);
        let keep = to == near || grant == near;
        assert_eq!(b.runner.asks.contains_key(&body), keep);
        assert_eq!(b.runner.granted.contains_key(&body), keep);
        assert_eq!(b.runner.controller.body(body).unwrap().pose.position, at);
    }
}

#[test]
fn i9319_an_arrival_keeps_the_grip_facing_only_for_the_joined_leader() {
    let (crew, body, join) = (id(100), id(2), id(102));
    let at = Vec3::new(0, 0, 30 * M);
    let (mut b, ground) = world(&[(body, at)]);
    let grip = Quat::from_yaw_mdeg(-90_000).unwrap();
    let outward = Quat::from_yaw_mdeg(90_000).unwrap();
    for (a, j, expected) in [
        (crew, Some(join), grip),
        (id(104), Some(join), outward),
        (crew, Some(id(105)), outward),
        (crew, None, outward),
    ] {
        b.runner.controller.face(body, grip).unwrap();
        let joins = j.map(|j| ((a, body), j)).into_iter().collect();
        let (arrived, walked) = b.take_places_facing(
            &[(a, body, id(108), ground, at, outward)],
            &joins,
            1,
            |a, b, j| (a, b, j) == (crew, body, join),
        );
        assert_eq!(arrived.placed, [(a, body)]);
        assert!(walked.is_empty());
        assert_eq!(b.runner.controller.input(body).unwrap().facing, expected);
        b.step(b.runner.now + b.runner.tick);
        assert_eq!(
            b.runner.controller.body(body).unwrap().pose.orientation,
            expected
        );
    }
}

#[test]
fn only_the_followers_finished_pickup_on_this_join_and_parent_is_released() {
    let (parent, follower, other) = (id(100), id(4), id(6));
    let join = id(204);
    let goal = Vec3::new(0, 0, 30 * M);
    let second = Vec3::new(3 * M, 0, 30 * M);
    let (mut b, ground) = world(&[
        (follower, Vec3::new(-M, 0, 30 * M)),
        (other, Vec3::new(2 * M, 0, 30 * M)),
    ]);
    let joins = BTreeMap::from([((parent, follower), join), ((parent, other), id(206))]);
    let todo = [
        (parent, follower, id(104), ground, goal, Quat::IDENTITY),
        (parent, other, id(106), ground, second, Quat::IDENTITY),
    ];
    let mut running = false;
    for _ in 0..100 {
        let (taken, _) = b.take_places_by(&todo, &joins);
        assert!(taken.off.is_empty());
        if taken.placed.len() == 2 {
            break;
        }
        if b.moving(follower) == Some(join) && b.runner.granted.contains_key(&follower) {
            b.release_pickup(parent, follower, join);
            assert_eq!(b.runner.asks[&follower].1, join);
            assert!(b.runner.running(follower));
            running = true;
        }
        b.step(b.runner.now + b.runner.tick);
    }
    assert!(running);
    assert!(!b.runner.running(follower));
    let child = id(101);
    let front_join = joins[&(parent, other)];
    let route = |to| [(child, other, id(106), ground, to, Quat::IDENTITY)];
    let lead = BTreeMap::from([((child, other), front_join)]);
    let outside = Vec3::new(100_000 * M, 0, 0);
    let (_, failed) = b.take_places_by(&route(outside), &lead);
    assert!(failed.is_empty());
    assert_eq!(b.runner.thing_of(other), Some(parent));
    assert_eq!(b.runner.thing_of(follower), Some(parent));
    assert_eq!(b.runner.granted[&other], second);
    b.release_pickup(child, follower, join);
    b.release_pickup(parent, follower, id(205));
    assert_eq!(b.runner.granted[&follower], goal);
    let (_, started) = b.take_places_by(&route(Vec3::new(4 * M, 0, 30 * M)), &lead);
    assert_eq!(started, [(child, other)]);
    assert_eq!(b.runner.thing_of(other), Some(child));
    b.release_pickup(parent, follower, join);
    assert!(!b.runner.asks.contains_key(&follower));
    assert!(!b.runner.granted.contains_key(&follower));
    assert_eq!(b.runner.asks[&other].1, front_join);
    assert!(b.runner.running(other));
}

#[test]
fn a_changed_place_keeps_a_valid_grant_and_turns_an_obsolete_walk_under_its_join() {
    let (activity, body, join) = (id(100), id(1), id(201));
    let key = (activity, body);
    let joins = BTreeMap::from([(key, join)]);
    let point = |x| Vec3::new(x, 0, 30 * M);
    let (mut b, ground) = world(&[(body, point(0))]);
    b.runner
        .activity_memberships(BTreeMap::from([(body, BTreeSet::from([activity]))]));
    let place = |x| [(activity, body, id(101), ground, point(x), Quat::IDENTITY)];
    let pos = |b: &Bodies| b.runner.controller.body(body).unwrap().pose.position;
    let old = 4 * M;
    let new = -2 * M;
    let (_, started) = b.take_places_by(&place(old), &joins);
    assert_eq!(started, [key]);
    for _ in 0..5 {
        b.step(b.runner.now + b.runner.tick);
    }
    let from = pos(&b);
    assert!(from.x > 0 && from.x < old);
    for target in [old, old - ON_PLACE] {
        let (_, started) = b.take_places_by(&place(target), &joins);
        assert!(started.is_empty());
        assert_eq!(b.runner.granted[&body], point(old));
        assert_eq!(b.runner.asks[&body].1, join);
    }

    // Turn back while still walking. The old request no longer fits, and
    // the new place must be reached without first walking to the old one.
    let (_, started) = b.take_places_by(&place(new), &joins);
    assert_eq!(started, [key]);
    assert_eq!(pos(&b), from);
    assert_eq!(b.runner.asks[&body].0.point(), point(new));
    assert_eq!(b.runner.asks[&body].1, join);
    for _ in 0..80 {
        let before = pos(&b);
        b.step(b.runner.now + b.runner.tick);
        assert!(pos(&b).x <= before.x);
        assert!(flat(before, pos(&b)) <= i128::from(WALK * b.runner.tick / M));
        let (taken, started) = b.take_places_by(&place(new), &joins);
        assert!(started.is_empty() && taken.off.is_empty());
        if taken.placed == [key] {
            assert!(flat(pos(&b), point(new)) <= i128::from(skills::route::ON_SPOT));
            return;
        }
    }
    panic!("the replacement walk did not finish");
}

/// #8308: an earlier member took the target, so another was granted a ring.
/// The worker must get back to the point under its original join once it clears.
#[test]
fn a_joined_place_retry_reclaims_the_original_point_only_once_clear() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Case {
        Free,
        Held,
        Withdraw,
        Handoff,
        AtRing,
    }
    use Case::*;

    for case in [Free, Held, Withdraw, Handoff, AtRing] {
        let (activity, worker, prior) = (id(100), id(4), id(6));
        let key = (activity, worker);
        let old = (activity, prior);
        let joins = BTreeMap::from([(key, id(204)), (old, id(206))]);
        let point = Vec3::new(0, 0, 30 * M);
        let other = Vec3::new(-2_500_000, 0, 30 * M);
        // Exercise a walk ended within ON_SPOT and one stopped by the planner
        // granting it a spot no nearer than where the worker already stands.
        let offset = if case == AtRing { 0 } else { 4_000 };
        let from = Vec3::new(0, 0, point.z + sim::spots::PITCH + offset);
        let (mut b, ground) = world(&[(worker, from), (prior, Vec3::new(-M, 0, 30 * M))]);
        let pos = |b: &Bodies, body| b.runner.controller.body(body).unwrap().pose.position;
        let place = |body: Id, to| {
            (
                activity,
                body,
                id(100 + body.counter()),
                ground,
                to,
                Quat::IDENTITY,
            )
        };
        let memberships = |members: &[Id]| {
            members
                .iter()
                .map(|&body| (body, BTreeSet::from([activity])))
                .collect()
        };
        b.runner.activity_memberships(memberships(&[worker, prior]));
        // Give the prior member a real grant and let it finish before the handoff.
        let initial = if case == Free { other } else { point };
        for _ in 0..100 {
            let (taken, _) = b.take_places_by(&[place(prior, initial)], &joins);
            assert!(taken.off.is_empty());
            if taken.placed.contains(&old) {
                break;
            }
            b.step(b.runner.now + b.runner.tick);
        }
        assert_eq!(b.runner.granted.get(&prior), Some(&initial));
        assert_eq!(b.runner.asks[&prior].1, joins[&old]);
        assert!(!b.runner.running(prior));
        assert!(flat(pos(&b, prior), initial) <= i128::from(skills::route::ON_SPOT));
        let mut displaced = false;
        let mut vacated = case == Free;
        let mut starts = 0;
        let mut exact = false;
        let mut ended = false;
        for _ in 0..400 {
            let mut todo = vec![place(worker, point)];
            if displaced && !vacated && case != Held {
                todo.push(place(prior, other));
            }
            let (taken, walked) = b.take_places_by(&todo, &joins);
            assert!(
                !taken.off.contains(&old),
                "the prior worker must be able to move away"
            );
            if taken.placed.contains(&old) {
                assert!(flat(pos(&b, prior), other) <= i128::from(ON_PLACE));
                vacated = true;
            }
            for k in walked {
                let (order, goal, joined, _) = b.place_moves[&k];
                assert!(joined);
                assert_eq!(order, joins[&k]);
                assert_eq!(goal, if k == key { point } else { other });
                if k == key {
                    starts += 1;
                }
            }
            let gap = flat(pos(&b, worker), point);
            if taken.placed.contains(&key) || taken.off.contains(&key) {
                let holder = b.taken_by(worker, ground, point);
                assert_eq!(displaced, case != Free);
                assert!(!b.runner.running(worker));
                assert_ne!(case, Withdraw);
                if case == Held {
                    assert_eq!(holder, Some(prior));
                    assert!(flat(pos(&b, prior), point) <= i128::from(skills::route::ON_SPOT));
                    assert_eq!(taken.off, [key]);
                    assert!(!taken.placed.contains(&key));
                    assert!(gap > i128::from(ON_PLACE));
                    assert!(!exact);
                } else {
                    assert_eq!(holder, None);
                    assert!(vacated && exact, "{case:?} starts={starts} gap={gap}");
                    assert!(gap <= i128::from(skills::route::ON_SPOT));
                    assert!(taken.placed.contains(&key) && taken.off.is_empty());
                }
                assert!(if case == Free {
                    starts == 1
                } else {
                    starts > 1
                });
                ended = true;
                break;
            }
            b.step(b.runner.now + b.runner.tick);
            assert!(
                flat(pos(&b, worker), pos(&b, prior))
                    >= 2 * i128::from(Size::Standard.radius_mm()) * 1000
            );
            if case == Withdraw && starts == 2 {
                // The leave filter in step_bodies runs before the next planner result.
                assert!(displaced && vacated);
                assert_eq!(b.moving(worker), Some(joins[&key]));
                b.retain_place_walks(|a, body, join| {
                    (a, body, join) != (activity, worker, Some(joins[&key]))
                });
                b.runner.activity_memberships(memberships(&[prior]));
                let stop = pos(&b, worker);
                for _ in 0..40 {
                    let (taken, started) = b.take_places_by(&[], &BTreeMap::new());
                    assert!(started.is_empty() && taken == Taken::default());
                    b.step(b.runner.now + b.runner.tick);
                    assert!(!b.runner.asks.contains_key(&worker));
                    assert!(!b.runner.granted.contains_key(&worker));
                    assert_eq!(b.moving(worker), None);
                    assert_eq!(pos(&b, worker), stop);
                }
                ended = true;
                break;
            }
            if let Some(&grant) = b.runner.granted.get(&worker) {
                let (target, order) = b.runner.asks[&worker];
                assert_eq!(
                    (target.node, target.point(), order),
                    (ground, point, joins[&key])
                );
                if grant == point {
                    exact = true;
                    assert_ne!(case, Held);
                } else if !displaced {
                    assert_eq!(b.taken_by(worker, ground, point), Some(prior));
                    assert_eq!(flat(grant, point), i128::from(sim::spots::PITCH));
                    assert!(flat(pos(&b, worker), grant) <= i128::from(skills::route::ON_SPOT));
                    displaced = true;
                }
            }
        }
        assert!(ended, "{case:?} no terminal place result");
    }
}

/// #5619: a point is taken from a walker by another body whose granted place is there, even one still on its way,
/// or by a body at rest within both bodies' radii of it (two standard bodies: 560 mm); never by a body walking
/// past, nor by one at rest on, or holding, a place a ring out (700 mm, `sim::spots::PITCH`). The holder is named.
#[test]
fn a_point_is_taken_by_its_holder_or_a_body_at_rest_never_by_one_passing_or_a_ring_out() {
    let (walker, other) = (id(1), id(2));
    let p = Vec3::new(0, 0, 30 * M);
    let from = Vec3::new(0, 0, 34 * M);
    let away = Vec3::new(0, 0, 36 * M);
    // At rest 300 mm from the point, holding nothing: it stands there, so the point is taken.
    let near = Vec3::new(300_000, 0, 30 * M);
    let (mut b, ground) = world(&[(walker, from), (other, near)]);
    assert_eq!(
        b.taken_by(walker, ground, p),
        Some(other),
        "a body at rest on the point"
    );
    // The same body walking (a skill runs on it), at the same place: passing by, it has not taken the point.
    let goal = b.goal(None, other, ground, Some(away)).expect("a goal");
    b.runner
        .send(
            other,
            Box::new(Route::sent(WALK, b.runner.tick)),
            goal,
            id(90),
        )
        .expect("sent");
    assert!(b.runner.running(other));
    assert_eq!(b.taken_by(walker, ground, p), None, "a body walking past");
    // At rest a ring out (700 mm): the room two standard bodies keep is 560 mm, so the walker still fits.
    let ring = Vec3::new(700_000, 0, 30 * M);
    let (b, ground) = world(&[(walker, from), (other, ring)]);
    assert_eq!(
        b.taken_by(walker, ground, p),
        None,
        "a body at rest a ring out"
    );
    // Still on its way, 6 m off, with the point granted for a target on the same node: it holds the point.
    let (mut b, ground) = world(&[(walker, from), (other, away)]);
    let goal = b.goal(None, other, ground, Some(p)).expect("a goal");
    b.runner
        .send(
            other,
            Box::new(Route::sent(WALK, b.runner.tick)),
            goal,
            id(91),
        )
        .expect("sent");
    b.runner.granted.insert(other, p);
    assert_eq!(
        b.taken_by(walker, ground, p),
        Some(other),
        "the point's holder, on its way"
    );
    // Granted a ring place instead: it holds no room the walker needs at the point.
    b.runner.granted.insert(other, ring);
    assert_eq!(
        b.taken_by(walker, ground, p),
        None,
        "a holder of a ring place"
    );
    // The walker's own place, and the walker itself at rest 450 mm off with an ask on the node, never take the point
    // from it.
    let (mut b, ground) = world(&[(walker, Vec3::new(450_000, 0, 30 * M)), (other, away)]);
    let goal = b.goal(None, walker, ground, Some(p)).expect("a goal");
    b.runner.asks.insert(walker, (goal, id(92)));
    b.runner.granted.insert(walker, p);
    assert!(!b.runner.running(walker));
    assert_eq!(b.taken_by(walker, ground, p), None, "its own place");
    // The room is both radii, 560 mm for two standard bodies: 559 mm off at rest takes the point, 561 mm does not.
    for (mm, taken) in [(559, Some(other)), (561, None)] {
        let (b, ground) = world(&[(walker, from), (other, Vec3::new(mm * 1000, 0, 30 * M))]);
        assert_eq!(b.taken_by(walker, ground, p), taken, "at rest {mm} mm off");
    }
}

/// #6950: an activity's members at rest keep no room from their co-members' places, as a holder of one of its
/// places keeps none. Twelve at rest on a 1.2 m grid, all members of one activity (as the world says each tick);
/// the six odd ones walk to their places on a ring of twelve round the grid's middle while the six even ones stay
/// at rest. Each walker ends on its place, not a ring out where a resting co-member stands within both radii of it.
#[test]
fn a_member_at_rest_keeps_a_co_member_off_its_place() {
    let grid = [
        (-0.6, 0.0),
        (0.6, 0.0),
        (-1.8, 0.0),
        (1.8, 0.0),
        (-1.8, -1.2),
        (-0.6, -1.2),
        (0.6, -1.2),
        (1.8, -1.2),
        (-1.8, 1.2),
        (-0.6, 1.2),
        (0.6, 1.2),
        (1.8, 1.2),
    ];
    let at: Vec<(Id, Vec3)> = grid
        .iter()
        .enumerate()
        .map(|(i, (x, z))| {
            (
                id(i as u64 + 1),
                Vec3::new((x * 1e6) as i64, 0, 30 * M + (z * 1e6) as i64),
            )
        })
        .collect();
    let (mut b, ground) = world(&at);
    b.runner.activity_memberships(
        at.iter()
            .map(|(who, _)| (*who, BTreeSet::from([id(100)])))
            .collect(),
    );
    let r = 900_000.0 * 12.0 / std::f64::consts::TAU;
    // The six odd members walk to their ring places; the six even ones stand at rest (one waiting for its move).
    let todo: Vec<(Id, Id, Id, Id, Vec3, Quat)> = (0..12u32)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 12.0;
            let p = Vec3::new((r * a.sin()) as i64, 0, 30 * M + (r * a.cos()) as i64);
            (
                id(100),
                id(u64::from(i) + 1),
                id(200 + u64::from(i)),
                ground,
                p,
                Quat::IDENTITY,
            )
        })
        .filter(|t| t.1.counter() % 2 == 1)
        .collect();
    let mut left = todo.clone();
    let mut now = b.runner.now;
    // Each walker ends a body's clearance from every body at rest (both radii, 560 mm): its place is never inside
    // another body. On its way it keeps the room any walk keeps passing a body (the crowd gate's 300 mm, #6523).
    let resting: Vec<Vec3> = at
        .iter()
        .filter(|(who, _)| who.counter() % 2 == 0)
        .map(|(_, p)| *p)
        .collect();
    let mut nearest = i128::MAX;
    for _ in 0..600 {
        let taken = b.take_places(&left);
        left.retain(|t| !taken.placed.contains(&(t.0, t.1)) && !taken.off.contains(&(t.0, t.1)));
        if left.is_empty() {
            break;
        }
        now += 50_000;
        b.step(now);
        for t in &todo {
            let p = b.runner.controller.body(t.1).expect("a body").pose.position;
            for q in &resting {
                nearest = nearest
                    .min((i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt());
            }
        }
    }
    let ended = todo
        .iter()
        .flat_map(|t| {
            let p = b.runner.controller.body(t.1).expect("a body").pose.position;
            resting
                .iter()
                .map(move |q| (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt())
        })
        .min()
        .unwrap_or(i128::MAX);
    println!("nearest a body at rest: {nearest} µm on the way, {ended} µm at the end");
    assert!(
        nearest >= 300_000,
        "a walker passed {nearest} µm from a body at rest"
    );
    assert!(
        ended >= 2 * i128::from(Size::Standard.radius_mm()) * 1000,
        "a walker ended {ended} µm from a body at rest"
    );
    let off: Vec<i128> = todo
        .iter()
        .map(|t| {
            let p = b.runner.controller.body(t.1).expect("a body").pose.position;
            (i128::from(p.x - t.4.x).pow(2) + i128::from(p.z - t.4.z).pow(2)).isqrt()
        })
        .collect();
    assert!(
        off.iter().all(|d| *d <= 150_000),
        "off their places {off:?} µm"
    );
}

/// #7427 review: a body's seat and carry reach is its own admitted build's, presets included: a short preset that
/// walks added beside a standard body reaches its own height's reach, a crew of both the least, and a look's new
/// height is admitted while the body stands free.
#[test]
fn each_body_is_judged_by_its_own_admitted_build() {
    let (one, two) = (id(1), id(2));
    let (mut town, ground) = crate::testbodies::town().expect("the test world");
    town.prepare_classes([Size::Small]).expect("the class");
    let short = Build {
        size: Size::Small,
        height_mm: 600,
        hover_mm: 0,
        grip_mm: None,
    };
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let place = |who: Id, x: i64, build: Build| {
        town.surfaces_for(build.size).expect("its surfaces")[&ground]
            .place_built(who, frame, Vec3::new(x, 0, 30 * M), Quat::IDENTITY, build)
            .expect("placed")
    };
    let (a, b2) = (
        place(one, -3 * M, Build::STANDARD),
        place(two, 3 * M, short),
    );
    let mut b = Bodies::new(town, 50_000).expect("the bodies");
    b.add_body_built(humanoid(), a, Build::STANDARD)
        .expect("added");
    b.add_body_built(humanoid(), b2, short).expect("added");
    let reach = sim::slots::standing_reach(short);
    assert_eq!(b.slots.own_reach(one), sim::slots::STANDARD_REACH);
    assert_eq!(b.slots.own_reach(two), reach);
    assert_eq!(
        b.slots.shared_reach(&[one, two]),
        sim::slots::STANDARD_REACH
    );
    let look = Build {
        height_mm: 1_500,
        ..Build::STANDARD
    };
    b.check_height(one, look).expect("a free body's height");
    b.admit_height(one, look).expect("admitted");
    assert_eq!(b.slots.own_reach(one), sim::slots::standing_reach(look));
    assert_eq!(
        b.check_height(
            two,
            Build {
                height_mm: 700,
                ..short
            }
        )
        .map(|_| ()),
        Ok(()),
        "a height on another class keeps that class"
    );
    assert_eq!(
        b.check_height(
            one,
            Build {
                size: Size::Small,
                ..look
            }
        )
        .unwrap_err()
        .name,
        "body-change-class"
    );
}

/// #7044: two members wider than standard whose places are nearer each other than the room the spot tables keep
/// between them (two medium bodies: 920 mm). Neither is left where it began: each walks nearer its place, the
/// taking ends, and a member is counted placed only on its place.
#[test]
fn wider_members_with_places_nearer_than_their_room_walk_nearer_and_are_never_counted_placed_off_them()
 {
    let (one, two) = (id(1), id(2));
    let at = [
        (
            one,
            Vec3::new(-3 * M, 0, 30 * M),
            Vec3::new(-300_000, 0, 30 * M),
        ),
        (
            two,
            Vec3::new(3 * M, 0, 30 * M),
            Vec3::new(300_000, 0, 30 * M),
        ),
    ];
    let (mut town, ground) = crate::testbodies::town().expect("the test world");
    town.prepare_classes([Size::Medium]).expect("the class");
    let build = Build {
        size: Size::Medium,
        ..Build::STANDARD
    };
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let placed: Vec<Moved> = at
        .iter()
        .map(|(who, from, _)| {
            town.surfaces_for(Size::Medium).expect("its surfaces")[&ground]
                .place_built(*who, frame, *from, Quat::IDENTITY, build)
                .expect("placed")
        })
        .collect();
    let mut b = Bodies::new(town, 50_000).expect("the bodies");
    for m in placed {
        b.add_body_built(humanoid(), m, build).expect("added");
    }
    b.runner.activity_memberships(
        at.iter()
            .map(|(who, _, _)| (*who, BTreeSet::from([id(100)])))
            .collect(),
    );
    let todo: Vec<_> = at
        .iter()
        .map(|(who, _, to)| (id(100), *who, *who, ground, *to, Quat::IDENTITY))
        .collect();
    let pos = |b: &Bodies, who: Id| b.runner.controller.body(who).expect("a body").pose.position;
    let mut left = todo.clone();
    let mut now = b.runner.now;
    let (mut placed, mut off) = (Vec::new(), Vec::new());
    for _ in 0..2400 {
        let taken = b.take_places(&left);
        placed.extend(taken.placed.iter().map(|k| k.1));
        off.extend(taken.off.iter().map(|k| k.1));
        left.retain(|t| !placed.contains(&t.1) && !off.contains(&t.1));
        if left.is_empty() {
            break;
        }
        now += 50_000;
        b.step(now);
    }
    let ends: Vec<i128> = at
        .iter()
        .map(|(who, _, to)| flat(pos(&b, *who), *to))
        .collect();
    let apart = flat(pos(&b, one), pos(&b, two));
    println!("placed {placed:?}, off {off:?}; off their places {ends:?} µm; {apart} µm apart");
    assert!(left.is_empty(), "takings never ended: {left:?}");
    for ((who, from, to), end) in at.iter().zip(&ends) {
        assert_eq!(
            placed.contains(who),
            *end <= i128::from(ON_PLACE),
            "counted placed only on its place: {end} µm off"
        );
        assert!(
            *end <= flat(*from, *to) - 1_000_000,
            "left {end} µm from its place, of {} µm as it began",
            flat(*from, *to)
        );
    }
    assert!(apart <= 2_000_000, "the two ended {apart} µm apart");
    assert!(
        apart >= i128::from(Size::Medium.apart_mm(Size::Medium)) * 1000,
        "sharing an activity gives no permission to touch: {apart} µm"
    );
}

/// #7044: a co-member at rest on a walker's very place, with no place of its own to take, keeps it. The walker is
/// never sent farther from its place: a walk granted a spot no nearer it than the walker stands is ended there,
/// it has not taken its place (`off`, never `placed`), it ends no farther from its place than it began and a
/// body's room from the member, and the member is not moved.
#[test]
fn a_walker_whose_place_is_kept_is_never_counted_placed_nor_sent_farther_from_it() {
    let (walker, member) = (id(1), id(2));
    let place = Vec3::new(0, 0, 30 * M);
    let from = Vec3::new(0, 0, 33 * M);
    let (mut b, ground) = world(&[(walker, from), (member, place)]);
    b.runner.activity_memberships(
        [walker, member]
            .into_iter()
            .map(|who| (who, BTreeSet::from([id(100)])))
            .collect(),
    );
    let todo = [(id(100), walker, id(200), ground, place, Quat::IDENTITY)];
    let mut now = b.runner.now;
    let (mut walks, mut taken) = (BTreeSet::new(), Taken::default());
    let pos = |b: &Bodies, who: Id| b.runner.controller.body(who).expect("a body").pose.position;
    let mut farthest = 0;
    for _ in 0..600 {
        taken = b.take_places(&todo);
        if taken != Taken::default() {
            break;
        }
        walks.extend(b.place_moves.values().map(|(w, ..)| *w));
        now += 50_000;
        b.step(now);
        farthest = farthest.max(flat(pos(&b, walker), place));
    }
    let end = flat(pos(&b, walker), place);
    println!(
        "the walker ended {end} µm from its place (farthest {farthest} µm) after {} walks: {taken:?}",
        walks.len()
    );
    assert!(!walks.is_empty(), "a walk to its place was started");
    assert_eq!(taken.off, vec![(id(100), walker)], "left off its place");
    assert!(taken.placed.is_empty(), "it has not taken its place");
    assert!(
        farthest <= flat(from, place),
        "the walker was sent away from its place: {farthest} µm"
    );
    assert!(
        end >= 2 * i128::from(Size::Standard.radius_mm()) * 1000,
        "the walker ended {end} µm from the member at rest"
    );
    assert_eq!(pos(&b, member), place, "the member at rest is not moved");
    assert!(!b.runner.running(walker), "its walk has ended");
}

/// #7044, the still holder: a co-member stands at rest on a walker's very place and has a place of its own to
/// take. It is the one moved, by its own place walk; the walker ends on its place, not a ring out, and both have
/// taken their places. The same with the holder's legs held for the first second (a move's, as the walker sets
/// out): the walker is kept off, waits where it stands, and walks again with the holder once its legs are free.
#[test]
fn a_still_co_member_on_a_walkers_place_walks_to_its_own_and_the_walker_takes_its_place() {
    for held in [false, true] {
        let (walker, holder) = (id(1), id(2));
        let place = Vec3::new(0, 0, 30 * M);
        let own = Vec3::new(900_000, 0, 30 * M);
        let from = Vec3::new(0, 0, 33 * M);
        let (mut b, ground) = world(&[(walker, from), (holder, place)]);
        b.runner.activity_memberships(
            [walker, holder]
                .into_iter()
                .map(|who| (who, BTreeSet::from([id(100)])))
                .collect(),
        );
        let legs = SkillShape {
            name: Name::new("test:legs").expect("a name"),
            claims: vec![Want::All(Class::Locomotion)],
            blocks: Vec::new(),
            cancelled_by: Vec::new(),
        };
        let mut busy = held.then(|| b.runner.controller.claim(holder, &legs).expect("its legs"));
        let todo = [
            (id(100), walker, id(200), ground, place, Quat::IDENTITY),
            (id(100), holder, id(201), ground, own, Quat::IDENTITY),
        ];
        let mut left = todo.to_vec();
        let mut now = b.runner.now;
        let mut sent = BTreeSet::new();
        let mut farthest = 0;
        for tick in 0..1200 {
            if tick == 20
                && let Some(d) = busy.take()
            {
                b.runner.controller.release(holder, d).expect("let go");
            }
            let taken = b.take_places(&left);
            assert_eq!(taken.off, Vec::new(), "nobody is left off its place");
            left.retain(|t| !taken.placed.contains(&(t.0, t.1)));
            if left.is_empty() {
                break;
            }
            sent.extend(b.place_moves.keys().map(|(_, who)| *who));
            now += 50_000;
            b.step(now);
            let p = b
                .runner
                .controller
                .body(walker)
                .expect("a body")
                .pose
                .position;
            farthest = farthest.max(flat(p, place));
        }
        let off: Vec<i128> = todo
            .iter()
            .map(|t| {
                let p = b.runner.controller.body(t.1).expect("a body").pose.position;
                flat(p, t.4)
            })
            .collect();
        println!("held {held}: off their places {off:?} µm; the walker's farthest {farthest} µm");
        assert!(left.is_empty(), "both have taken their places: {left:?}");
        assert_eq!(
            sent,
            BTreeSet::from([walker, holder]),
            "each by its own walk"
        );
        assert!(
            off.iter().all(|d| *d <= i128::from(ON_PLACE)),
            "off their places {off:?} µm"
        );
        assert!(
            farthest <= flat(from, place),
            "the walker was sent away from its place: {farthest} µm"
        );
    }
}

/// #8145: of a build's two members whose ways to their places meet, both kept from walking at first, the one named
/// first goes and the other stands until it is there; so too round a third who stands between them, after a
/// restart before the turn of either. Where the second stands on the first one's place and has to pass it, its turn
/// is next, then the first one's again. Two whose ways do not meet set out together, and so where one stands on the
/// other's place and walks out of its way.
#[test]
fn i8145_two_in_each_others_way_go_one_after_the_other_and_others_together() {
    let (one, two, third) = (id(1), id(2), id(3));
    let at = |x: i64, z: i64| Vec3::new(x * 1_000, 0, 30 * M + z * 1_000);
    // Where the second stands and goes, a third between them, and whether the two ways meet.
    let head_on = (at(2_000, 0), at(-2_000, 0));
    let beside = (at(0, 2_000), at(3_000, 2_000));
    let past_it = (at(3_000, 0), at(-2_000, 0));
    let off_it = (at(3_000, 0), at(3_000, 2_000));
    for ((from, to), between, meet, restart) in [
        (head_on, None, true, false),
        (head_on, None, true, true),
        (head_on, Some(at(1_000, 100)), true, false),
        (past_it, None, true, false),
        (beside, None, false, false),
        (off_it, None, false, false),
    ] {
        for turned in [false, true] {
            let mut stand = vec![(one, at(0, 0)), (two, from)];
            stand.extend(between.map(|p| (third, p)));
            let of = |(who, _): &(Id, Vec3)| (*who, BTreeSet::from([id(100)]));
            let begun = || {
                let (mut b, ground) = world(&stand);
                b.runner
                    .activity_memberships(stand.iter().map(of).collect());
                (b, ground)
            };
            let (mut b, ground) = begun();
            let legs = SkillShape {
                name: Name::new("test:legs").expect("a name"),
                claims: vec![Want::All(Class::Locomotion)],
                blocks: Vec::new(),
                cancelled_by: Vec::new(),
            };
            let hold = |b: &mut Bodies| {
                let c = &mut b.runner.controller;
                [one, two].map(|who| (who, c.claim(who, &legs).expect("its legs")))
            };
            let mut busy = hold(&mut b);
            let mut left = vec![
                (id(100), one, one, ground, at(3_000, 0), Quat::IDENTITY),
                (id(100), two, two, ground, to, Quat::IDENTITY),
            ];
            if turned {
                left.reverse();
            }
            let first = left[0].1;
            let mut now = b.runner.now;
            let mut walked: Vec<BTreeSet<Id>> = Vec::new();
            for tick in 0..800 {
                if restart && tick == 15 {
                    (b, _) = begun();
                    busy = hold(&mut b);
                    now = b.runner.now;
                }
                if tick == if restart { 35 } else { 20 } {
                    for (who, d) in busy {
                        b.runner.controller.release(who, d).expect("let go");
                    }
                }
                let (taken, _) = b.take_places_facing(&left, &BTreeMap::new(), 0, |_, _, _| false);
                assert_eq!(taken.off, Vec::new(), "nobody is left off its place");
                left.retain(|t| !taken.placed.contains(&(t.0, t.1)));
                let walks: BTreeSet<Id> = b.place_moves.keys().map(|k| k.1).collect();
                if !walks.is_empty() && walked.last() != Some(&walks) {
                    walked.push(walks);
                }
                if left.is_empty() {
                    break;
                }
                now += 50_000;
                b.step(now);
            }
            assert!(left.is_empty(), "both are on their places: {left:?}");
            if meet {
                let other = if first == one { two } else { one };
                let again = (from == past_it.0 && first == one).then_some(first);
                let order = [first, other].into_iter().chain(again);
                let order: Vec<_> = order.map(|who| BTreeSet::from([who])).collect();
                assert_eq!(walked, order, "from {from:?}, turned {turned}");
            } else {
                assert_eq!(walked[0], BTreeSet::from([one, two]), "together");
            }
        }
    }
}

/// #8145: two who never get through: each walk ends where it began, 15 s on, as the world ends one that gets
/// nowhere. A build's two have a try each and are left off their places 45 s after they set out. Two of another
/// activity walk together each time, for 90 s, as they did.
#[test]
fn i8145_a_builds_members_are_left_off_their_places_after_a_try_each() {
    use crate::engine::steps::LED_GIVEN_UP;
    const S: Micros = 1_000_000;
    let (one, two) = (id(1), id(2));
    let at = |x: i64| Vec3::new(x * M, 0, 30 * M);
    let left_off = |build: bool| {
        let (mut b, ground) = world(&[(one, at(0)), (two, at(2))]);
        let of = |who| (who, BTreeSet::from([id(100)]));
        b.runner
            .activity_memberships([one, two].map(of).into_iter().collect());
        let todo = [(one, at(3)), (two, at(-2))]
            .map(|(who, to)| (id(100), who, who, ground, to, Quat::IDENTITY));
        let builds = if build { 0 } else { todo.len() };
        let (from, mut walked) = (b.runner.now, Vec::new());
        loop {
            let (taken, _) = b.take_places_facing(&todo, &BTreeMap::new(), builds, |_, _, _| false);
            assert_eq!(taken.placed, Vec::new());
            if !taken.off.is_empty() {
                assert_eq!(taken.off.len(), 2);
                return ((b.runner.now - from) / S, walked);
            }
            let walks: Vec<Id> = b.place_moves.keys().map(|k| k.1).collect();
            assert!(!walks.is_empty() && walked.len() < 10, "{walked:?}");
            for who in &walks {
                b.runner.end_order(*who);
                b.live.remove(who);
            }
            walked.push(walks);
            b.runner.now += 15 * S;
        }
    };
    let both = vec![one, two];
    let in_turn = vec![both.clone(), vec![one], vec![two]];
    assert_eq!(left_off(true), (45, in_turn));
    assert_eq!(left_off(false), (90, vec![both; 6]));
    // One came onto its place: the rest again at once, and their time begins anew.
    assert_eq!(
        walk_again(Some((2, 1, 30 * S, 15 * S)), 1, 40 * S, Some(LED_GIVEN_UP)),
        Again::Walk(0, 40 * S)
    );
}

/// #7794: one held back for a pass so that the other gets by, off its place already or not, is no way come free:
/// the two are left off their places as soon as without it.
#[test]
fn i7794_one_held_back_to_let_another_by_leaves_the_count_as_it_is() {
    const S: Micros = 1_000_000;
    let (one, two) = (id(1), id(2));
    let at = |x: i64| Vec3::new(x * M, 0, 30 * M);
    for held in [None, Some(1), Some(2)] {
        let (mut b, ground) = world(&[(one, at(0)), (two, at(2))]);
        let of = |who| (who, BTreeSet::from([id(100)]));
        b.runner
            .activity_memberships([one, two].map(of).into_iter().collect());
        let both = [(one, at(3)), (two, at(-2))]
            .map(|(who, to)| (id(100), who, who, ground, to, Quat::IDENTITY));
        let from = b.runner.now;
        let mut off = Vec::new();
        for pass in 0..10 {
            let mut todo = both.to_vec();
            if held == Some(pass) {
                todo.truncate(1);
                b.stand_by.insert((id(100), two));
            }
            let (taken, _) = b.take_places_facing(&todo, &BTreeMap::new(), 0, |_, _, _| false);
            if !taken.off.is_empty() {
                off = taken.off;
                break;
            }
            let walks: Vec<Id> = b.place_moves.keys().map(|k| k.1).collect();
            assert!(held != Some(pass) || !walks.contains(&two), "it stands");
            for who in walks {
                b.runner.end_order(who);
                b.live.remove(&who);
            }
            b.runner.now += 15 * S;
        }
        assert_eq!((off.len(), (b.runner.now - from) / S), (2, 45), "{held:?}");
    }
}

/// #7794: so too for one held back in the middle of its walk: the two are left off their places once its own walk
/// after that has ended, and their time does not begin anew.
#[test]
fn i7794_one_held_back_in_the_middle_of_its_walk_is_still_off_its_place() {
    const S: Micros = 1_000_000;
    let (one, two) = (id(1), id(2));
    let at = |x: i64| Vec3::new(x * M, 0, 30 * M);
    let left_off = |held: Option<Micros>| {
        let (mut b, ground) = world(&[(one, at(0)), (two, at(2))]);
        let of = |who| (who, BTreeSet::from([id(100)]));
        b.runner
            .activity_memberships([one, two].map(of).into_iter().collect());
        let both = [(one, at(3)), (two, at(-2))]
            .map(|(who, to)| (id(100), who, who, ground, to, Quat::IDENTITY));
        let from = b.runner.now;
        // Since when each walks: a walk that gets nowhere ends after 15 s.
        let mut since: BTreeMap<Id, Micros> = BTreeMap::new();
        for _ in 0..30 {
            let t = b.runner.now - from;
            let mut todo = both.to_vec();
            if held == Some(t) {
                assert!(since.contains_key(&two), "it walks: {since:?}");
                todo.truncate(1);
                b.stand_by.insert((id(100), two));
            }
            let (taken, _) = b.take_places_facing(&todo, &BTreeMap::new(), 0, |_, _, _| false);
            if !taken.off.is_empty() {
                return (taken.off.len(), t / S);
            }
            let walks: Vec<Id> = b.place_moves.keys().map(|k| k.1).collect();
            since.retain(|who, _| walks.contains(who));
            b.runner.now += 5 * S;
            for who in walks {
                let begun = *since.entry(who).or_insert(t);
                if t + 5 * S - begun >= 15 * S {
                    b.runner.end_order(who);
                    b.live.remove(&who);
                    since.remove(&who);
                }
            }
        }
        (0, 0)
    };
    assert_eq!(left_off(None), (2, 45));
    assert_eq!(left_off(Some(35 * S)), (2, 55));
}

fn flat(p: Vec3, q: Vec3) -> i128 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt()
}

/// #7044: the members of `shape`, standing at rest on `grid` (m, round the test ground's (0, 30 m)), join one a
/// second in the grid's order, as #6481's scenes do; those that have not joined yet stand among them, of no
/// activity. On each join every member is to take the place the shape has for the count now (its index among
/// them, `sim::activity::places::in_shapes`), in a frame at the grid's middle. Then the last `leave` leave, one a
/// second, and stay where they stand; on each leave the shape is laid clear of the bodies at rest that are not its
/// members, as `sim::activity::Activities::pending_places` lays it (#7111, `sim::activity::places::clear_of`).
/// Every member is sent a place walk; no walk takes a member away from its place; once all have joined, and once
/// the leavers have left, every member stands on its own place.
fn joined_one_by_one(
    shape: replica::arrange::Shape,
    apart: i64,
    grid: &[(f64, f64)],
    leave: usize,
    sizes: &[Size],
) -> usize {
    let arrange = replica::arrange::Arrange {
        shape,
        apart: Some(apart),
        row: None,
        facing: replica::arrange::Facing::Centre,
    };
    let mut middle = Vec3::new(0, 0, 30 * M);
    let at: Vec<(Id, Vec3)> = grid
        .iter()
        .enumerate()
        .map(|(i, (x, z))| {
            let p = Vec3::new((x * 1e6) as i64, 0, middle.z + (z * 1e6) as i64);
            (id(i as u64 + 1), p)
        })
        .collect();
    let (mut b, ground) = if sizes.is_empty() {
        world(&at)
    } else {
        let (mut town, ground) = crate::testbodies::town().expect("the test world");
        town.prepare_classes(sizes.iter().copied())
            .expect("the classes");
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let build = |size: Size| Build {
            size,
            ..Build::STANDARD
        };
        let placed: Vec<(Moved, Build)> = at
            .iter()
            .zip(sizes)
            .map(|((who, p), size)| {
                let m = town.surfaces_for(*size).expect("its surfaces")[&ground]
                    .place_built(*who, frame, *p, Quat::IDENTITY, build(*size))
                    .expect("placed");
                (m, build(*size))
            })
            .collect();
        let mut b = Bodies::new(town, 50_000).expect("the bodies");
        for (m, build) in placed {
            b.add_body_built(humanoid(), m, build).expect("added");
        }
        (b, ground)
    };
    let activity = id(100);
    let pos = |b: &Bodies, who: Id| b.runner.controller.body(who).expect("a body").pose.position;
    let places = |count: usize, middle: Vec3| -> Vec<(Id, Id, Id, Id, Vec3, Quat)> {
        replica::arrange::around_sized(&arrange, count as u64, &sizes[..count.min(sizes.len())])
            .into_iter()
            .zip(&at)
            .map(|((p, _), (who, _))| {
                let to = Vec3::new(middle.x + p.x, 0, middle.z + p.z);
                (activity, *who, *who, ground, to, Quat::IDENTITY)
            })
            .collect()
    };
    let mut now = b.runner.now;
    let mut sent: BTreeSet<Id> = BTreeSet::new();
    // Each place walk under way: where it goes, and how far from there its member stood as it began.
    let mut walks: BTreeMap<Id, (Id, Vec3, i128)> = BTreeMap::new();
    let (mut ends, mut on, mut away) = (0, 0, 0i128);
    let n = at.len();
    let mut left_on_way = 0;
    let counts: Vec<usize> = (2..=n).chain((n - leave..n).rev()).collect();
    for (k, &count) in counts.iter().enumerate() {
        b.runner.activity_memberships(
            at[..count]
                .iter()
                .map(|(who, _)| (*who, BTreeSet::from([activity])))
                .collect(),
        );
        // #7111: a leave lays the shape clear of the bodies at rest that are not its members.
        if k > 0 && count < counts[k - 1] {
            let size = |i: usize| sizes.get(i).copied().unwrap_or(Size::Standard);
            let laid: Vec<(Id, Vec3, Size)> = places(count, middle)
                .iter()
                .enumerate()
                .map(|(i, t)| (t.1, t.4, size(i)))
                .collect();
            let sized: Vec<(Vec3, Size)> = laid.iter().map(|l| (l.1, l.2)).collect();
            // As worldd's engine has them: at rest, or on a place walk of this activity, which ends where it
            // stands as the leaver has left (#7111: the last leaver leaves on its way).
            let moving = b.runner.running_bodies();
            let walks = b.place_walks();
            let mut on_way = 0;
            let still: Vec<(Vec3, Size)> = at[count..]
                .iter()
                .enumerate()
                .filter(|(_, (who, _))| {
                    let walking = walks.contains(&(activity, *who));
                    on_way += usize::from(walking);
                    !moving.contains(who) || walking
                })
                .map(|(i, (who, _))| (pos(&b, *who), size(count + i)))
                .collect();
            let from: Vec<Vec3> = laid.iter().map(|l| pos(&b, l.0)).collect();
            let town = &mut b.town;
            let stood = |(dx, dz): (i64, i64)| {
                laid.iter()
                    .zip(&from)
                    .filter(|((who, p, _), f)| {
                        let p = Vec3::new(p.x + dx, p.y, p.z + dz);
                        town.view_for(*who)
                            .is_ok_and(|v| v.stand_reached(ground, p, (ground, **f)).is_some())
                    })
                    .count()
            };
            let (dx, dz) = sim::activity::places::clear_of(&sized, &still, middle, stood);
            middle = Vec3::new(middle.x + dx, 0, middle.z + dz);
            left_on_way += on_way;
            println!(
                "{shape:?} of {count}: laid {dx} µm, {dz} µm off the bodies at rest ({on_way} left on its way)"
            );
        }
        let todo = places(count, middle);
        let mut left = todo.clone();
        let mut offs: BTreeSet<Id> = BTreeSet::new();
        // A second to the next join or leave; all have joined, or all the leavers left: until every taking ends.
        let settle = count == n || k + 1 == counts.len();
        for tick in 0..if settle { 2400 } else { 20 } {
            let taken = b.take_places(&left);
            offs.extend(taken.off.iter().map(|o| o.1));
            left.retain(|t| {
                !taken.placed.contains(&(t.0, t.1)) && !taken.off.contains(&(t.0, t.1))
            });
            // The walks that ended in this pass, and those that began.
            let live: BTreeMap<Id, (Id, Vec3)> = b
                .place_moves
                .iter()
                .map(|((_, who), &(id, goal, ..))| (*who, (id, goal)))
                .collect();
            walks.retain(|who, (w, goal, began)| {
                if live.get(who).is_some_and(|(l, _)| l == w) {
                    return true;
                }
                let gap = flat(pos(&b, *who), *goal);
                ends += 1;
                on += usize::from(gap <= i128::from(ON_PLACE));
                away = away.max(gap - *began);
                false
            });
            for (who, (w, goal)) in live {
                sent.insert(who);
                let began = flat(pos(&b, who), goal);
                walks.entry(who).or_insert((w, goal, began));
            }
            if settle && left.is_empty() {
                println!("{shape:?} of {count}: every taking ended after {tick} ticks");
                break;
            }
            now += 50_000;
            b.step(now);
        }
        if !settle {
            continue;
        }
        let off: Vec<i128> = todo.iter().map(|t| flat(pos(&b, t.1), t.4)).collect();
        let placed = off.iter().filter(|d| **d <= i128::from(ON_PLACE)).count();
        let mut nearest = i128::MAX;
        for (i, t) in todo.iter().enumerate() {
            for u in &todo[i + 1..] {
                nearest = nearest.min(flat(pos(&b, t.1), pos(&b, u.1)));
            }
        }
        println!(
            "{shape:?} of {count}: {placed} of {count} members on their places (off {off:?} µm); the nearest two \
             {nearest} µm apart; walk ends on their place so far: {on} of {ends}; sent a place walk: {} of {n}",
            sent.len()
        );
        assert!(left.is_empty(), "takings never ended: {left:?}");
        // Every member stands on its place, the leavers' too having left: none is reported off.
        for (t, d) in todo.iter().zip(&off) {
            let on_place = *d <= i128::from(ON_PLACE);
            assert!(
                on_place && !offs.contains(&t.1),
                "{shape:?} of {count}: off their places {off:?} µm"
            );
        }
        assert!(
            nearest >= 2 * i128::from(Size::Standard.radius_mm()) * 1000 - 2 * i128::from(ON_PLACE),
            "two members {nearest} µm apart"
        );
    }
    assert_eq!(sent.len(), n, "every member is sent a place walk: {sent:?}");
    assert!(
        away <= 300_000,
        "a place walk left its member {away} µm farther from its place than it began"
    );
    left_on_way
}

/// #7044, #6481's ring scene (A1): twelve on a 1.2 m grid join a ring 0.9 m apart one a second, then four leave.
#[test]
fn a_ring_joined_one_by_one_closes_with_every_member_on_its_place() {
    let grid = [
        (-0.6, 0.0),
        (0.6, 0.0),
        (-1.8, 0.0),
        (1.8, 0.0),
        (-1.8, -1.2),
        (-0.6, -1.2),
        (0.6, -1.2),
        (1.8, -1.2),
        (-1.8, 1.2),
        (-0.6, 1.2),
        (0.6, 1.2),
        (1.8, 1.2),
    ];
    joined_one_by_one(replica::arrange::Shape::Ring, 900_000, &grid, 4, &[]);
}

/// #7044, #6481's rows scene (A2): twenty on a 1.2 m grid join rows 1.5 m apart one a second.
#[test]
fn rows_joined_one_by_one_close_with_every_member_on_its_place() {
    let mut grid = vec![(0.0, -0.6), (0.0, 0.6)];
    for z in [-1.8, -0.6, 0.6, 1.8] {
        for x in [-2.4, -1.2, 0.0, 1.2, 2.4] {
            if !grid.contains(&(x, z)) {
                grid.push((x, z));
            }
        }
    }
    joined_one_by_one(replica::arrange::Shape::Rows, 1_500_000, &grid, 0, &[]);
}

/// #7081 A1: #6481's scenes with bodies of mixed sizes, as its renders have them (giant, large, medium, and a
/// standard one), at rest on a grid wide enough for them. The ring and the rows are spaced by their members' rooms
/// (`replica::arrange::around_sized`), so every member is granted its own place and ends on it.
#[test]
fn a_ring_and_rows_of_mixed_sizes_close_with_every_member_on_its_place() {
    let size = |i: usize| match i {
        _ if i % 7 == 1 => Size::Giant,
        _ if i % 5 == 2 => Size::Large,
        _ if i % 6 == 3 => Size::Standard,
        _ => Size::Medium,
    };
    let mut grid = Vec::new();
    for z in [-6.0, -2.0, 2.0, 6.0] {
        for x in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            grid.push((x, z));
        }
    }
    let sizes: Vec<Size> = (0..grid.len()).map(size).collect();
    // #7111: four leave the ring, one a second, some on their way to their places; each who stays ends on its own.
    let on_way = joined_one_by_one(
        replica::arrange::Shape::Ring,
        900_000,
        &grid[4..16],
        4,
        &sizes[4..16],
    );
    assert!(on_way > 0, "a leaver left on its way to its place");
    joined_one_by_one(replica::arrange::Shape::Rows, 1_500_000, &grid, 0, &sizes);
}
