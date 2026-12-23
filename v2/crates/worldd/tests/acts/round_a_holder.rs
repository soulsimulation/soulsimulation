//! #9252: a body stays by its order off the corner of a house, so near it that a walker keeping to the wall cannot pass
//! between them. Every shortest way round the corner leads through that gap, while the ground beyond the body is open.
//! In a served world, whose ways are looked for off its clock, the walker goes round the body and is past it within 4 s
//! of coming near it, both ways along the house. Before, it paced to and fro there until the world's shoulder turn: 10.5
//! and 12.6 s with the body 175 mm farther out than a walker's own way.
//! `cargo test -p worldd --test acts round_a_holder -- --nocapture`.
use super::*;

const M: i64 = 1_000_000;

fn dist(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

/// A point by the test world's house, µm along its own axes from its middle, on the ground.
fn by_the_house(x: i64, z: i64) -> Vec3 {
    let (town, nodes) = town_named();
    let h = town.tree.handle(nodes["building"]).unwrap();
    let place = town.tree.node(h).unwrap().place().unwrap();
    let p = place.orientation.rotate(Vec3::new(x, 0, z)).unwrap();
    Vec3::new(place.position.x + p.x, 0, place.position.z + p.z)
}

/// The first walker at `from`, and the second body at `holder`, staying there by its own order.
fn one_stays(from: Vec3, holder: Vec3) -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = town();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let place = |who, at| town.surfaces[&ground].place(who, frame, at, Quat::IDENTITY);
    let (one, two) = (place(w1(), from)?, place(w2(), holder)?);
    let mut b = Bodies::new(town, 50_000)?;
    b.add_body(humanoid(), one)?;
    b.add_body(humanoid(), two)?;
    b.runner.staying.insert(w2());
    Ok(b)
}

/// The first walker's path in the world's log: each of its motions, when and where.
fn path(run: &Run) -> Vec<(i64, Vec3)> {
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut path = Vec::new();
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        for e in Part::read(&rec).unwrap().effects {
            let Body::Changes(cs) = &e.body else { continue };
            path.extend(cs.iter().filter_map(|c| match &c.change {
                Change::Motion(h) if h.node == w1() => Some((h.at, h.pose.position)),
                _ => None,
            }));
        }
    }
    path
}

#[test]
fn i9252_a_walker_is_past_a_body_that_closes_the_way_at_a_corner_within_4_s() {
    let (one, other) = (by_the_house(11 * M, 0), by_the_house(2 * M, 9 * M));
    let corner = by_the_house(8 * M, 6 * M);
    // With nobody there it passes the corner as near as the ground lets it.
    let run = lockstep_with(move || one_stays(one, at2()));
    let (answer, _) = walk_in(&run, other, 400);
    assert!(matches!(answer, (1, Ok(_))), "alone: {answer:?}");
    let way = path(&run);
    run.world.stop();
    let near = (way.windows(2))
        .flat_map(|w| {
            let (p, q) = (w[0].1, w[1].1);
            (0..=10)
                .map(move |k| Vec3::new(p.x + (q.x - p.x) * k / 10, 0, p.z + (q.z - p.z) * k / 10))
        })
        .min_by_key(|p| dist(*p, corner))
        .unwrap();
    let l = dist(near, corner);
    let mut late = Vec::new();
    for off in [125, 150, 175, 200] {
        let holder = Vec3::new(
            near.x + (near.x - corner.x) * off * 1000 / l,
            0,
            near.z + (near.z - corner.z) * off * 1000 / l,
        );
        for (from, to) in [(one, other), (other, one)] {
            let run = lockstep_with(move || one_stays(from, holder));
            let (answer, rungs) = walk_in(&run, to, 600);
            let way = path(&run);
            // Near it: within a metre. Past it: nearer the goal than the body is by two bodies' width.
            let met = way.iter().find(|(_, p)| dist(*p, holder) < M);
            let past = way
                .iter()
                .find(|(_, p)| dist(*p, to) + 300_000 < dist(holder, to));
            let took = met.zip(past).map(|(a, b)| b.0 - a.0);
            println!(
                "#9252 off {off} mm: past it {took:?} us after coming near, {answer:?}, rungs {:?}",
                names(&rungs)
            );
            if took.is_none_or(|t| t > 4_000_000) || !matches!(answer, (1, Ok(_))) {
                late.push((off, from == one, took));
            }
            assert_eq!(at(&run.replay(), w2()), holder, "nobody moves the body");
            assert_walked(&run, w1(), &[holder]);
            run.world.stop();
        }
    }
    assert!(late.is_empty(), "{late:?}");
}

/// TRIAL, never merged: the served walk past bodies at many places off the corner.
#[test]
#[ignore = "trial"]
fn trial_served() {
    let (one, other) = (by_the_house(11 * M, 0), by_the_house(2 * M, 9 * M));
    let corner = by_the_house(8 * M, 6 * M);
    let run = lockstep_with(move || one_stays(one, at2()));
    walk_in(&run, other, 400);
    let way = path(&run);
    run.world.stop();
    let near = (way.windows(2))
        .flat_map(|w| {
            let (p, q) = (w[0].1, w[1].1);
            (0..=10)
                .map(move |k| Vec3::new(p.x + (q.x - p.x) * k / 10, 0, p.z + (q.z - p.z) * k / 10))
        })
        .min_by_key(|p| dist(*p, corner))
        .unwrap();
    let l = dist(near, corner);
    println!("S9252 alone: {} mm off the corner", l / 1000);
    let mut cases: Vec<Vec<i64>> = (-4..=28).map(|k| vec![k * 25]).collect();
    for a in 0..=10 {
        cases.push(vec![a * 50, a * 50 + 400]);
        cases.push(vec![a * 50, a * 50 + 500]);
        cases.push(vec![a * 50, a * 50 + 400, a * 50 + 800]);
    }
    for offs in cases {
        let holders: Vec<Vec3> = (offs.iter())
            .map(|off| {
                Vec3::new(
                    near.x + (near.x - corner.x) * off * 1000 / l,
                    0,
                    near.z + (near.z - corner.z) * off * 1000 / l,
                )
            })
            .collect();
        for (from, to) in [(one, other), (other, one)] {
            let hs = holders.clone();
            let run = lockstep_with(move || {
                let mut b = one_stays(from, hs[0])?;
                let (town, ground) = town();
                let frame = Frame {
                    node: ground,
                    slot: None,
                };
                for (k, h) in hs[1..].iter().enumerate() {
                    let who = id(40 + k as u64);
                    b.add_body(
                        humanoid(),
                        town.surfaces[&ground].place(who, frame, *h, Quat::IDENTITY)?,
                    )?;
                    b.runner.staying.insert(who);
                }
                Ok(b)
            });
            let (answer, rungs) = walk_in(&run, to, 700);
            let way = path(&run);
            let met = (way.iter()).find(|(_, p)| holders.iter().any(|h| dist(*p, *h) < M));
            let past = (way.iter()).find(|(_, p)| {
                holders
                    .iter()
                    .all(|h| dist(*p, to) + 300_000 < dist(*h, to))
            });
            let took = met.zip(past).map(|(a, b)| (b.0 - a.0) / 1000);
            println!(
                "S9252 offs {offs:?} back {}: past {took:?} ms, ok {}, ended {:?} ms, rungs {:?}",
                from == other,
                matches!(answer, (1, Ok(_))),
                way.last().map(|w| w.0 / 1000),
                names(&rungs)
            );
            run.world.stop();
        }
    }
}
