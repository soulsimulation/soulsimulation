
/// RdT2: one walker exactly on each end of every link taken in turns, each on its way to beyond the other end.
#[test]
fn rdt_both_ends_taken() {
    use sim::links::turns::narrow;
    let (t0, _) = town();
    let links: Vec<_> = t0.buildings.iter().flat_map(|b| b.links.iter())
        .filter(|l| l.ends.iter().all(Option::is_some) && l.blocked.is_none()).cloned().collect();
    let mut tally: BTreeMap<String, [usize; 6]> = BTreeMap::new();
    for l in links {
        let e = [l.ends[0].unwrap(), l.ends[1].unwrap()];
        // Goals on either floor, 1.5 to 3 m from the end, wherever a body can stand.
        let goals = |t: &Town, e: &sim::links::End| -> Vec<Vec3> {
            let m = e.middle();
            let mut v = Vec::new();
            for r in [1_500_000i64, 2_200_000, 3_000_000] {
                for (x, z) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                    let p = Vec3::new(m.x + x * r, m.y, m.z + z * r);
                    if let Some(s) = t.surfaces.get(&e.floor)
                        && let Ok(b) = s.place(id(0), Frame { node: e.floor, slot: None }, p, Quat::IDENTITY)
                        && dist(b.pose.position, p) < 100_000 { v.push(b.pose.position); }
                }
            }
            v
        };
        let (ga, gb) = (goals(&t0, &e[1]), goals(&t0, &e[0]));
        for (i, (to_b, to_a)) in ga.iter().zip(gb.iter()).enumerate().take(4) {
            for ladder in [true] {
                let (mut t, _) = town();
                let mut c = Runner::new(TICK);
                let mut lad = Ladder::new();
                let mut on = [i64::MAX; 2];
                let mut fits = true;
                for (k, (from, to, goal)) in [(e[0], e[1], *to_b), (e[1], e[0], *to_a)].into_iter().enumerate() {
                    let m = from.middle();
                    let near = if k == 0 { *to_a } else { *to_b };
                    let gone = Vec3::new(m.x + (near.x - m.x).signum() * 300_000, m.y, m.z + (near.z - m.z).signum() * 300_000);
                    if let Some(s) = t.surfaces.get(&from.floor)
                        && let Ok(b) = s.place(id(50 + k as u64), Frame { node: from.floor, slot: None }, gone, Quat::IDENTITY)
                    { c.add_body(humanoid(), b).expect("a body"); c.stay(id(50 + k as u64)); } else { fits = false; break }
                    let side = Vec3::new(near.x + 600_000 * (near.z - m.z).signum(), near.y, near.z + 600_000 * (near.x - m.x).signum());
                    let m = side;
                    let Some(s) = t.surfaces.get(&from.floor) else { fits = false; break };
                    let Ok(body) = s.place(id(1 + k as u64), Frame { node: from.floor, slot: None }, m, Quat::IDENTITY) else { fits = false; break };
                    let Ok(legs) = walk(&mut c, &mut t, body, SPEED, to.floor, goal) else { fits = false; break };
                    if legs[0].link != Some(l.id) { fits = false; break }
                    on[k] = dist(body.pose.position, legs[0].to);
                    lad.add(id(1 + k as u64), id(1 + k as u64), SPEED, to.floor, goal, legs);
                }
                let row = tally.entry(format!("{:?} narrow {}", l.kind, narrow(&l))).or_default();
                if !fits { row[5] += 1; continue; }
                let mut ticks = 0;
                while ticks < 12_000 && !lad.done(&c) { lad.step(&mut c, &mut t).expect("steps"); ticks += 1; }
                let done = (1..=2).filter(|k| arrived(&c, id(*k)).is_some()).count();
                let still = (1..=2).filter(|k| c.running(id(*k))).count();
                row[0] += 1; row[1] += done; row[2] += still; row[3] += 2 - done - still; row[4] = row[4].max(ticks);
                if done < 2 || ticks > 600 {
                    println!("RDT T {:?} {} width {} goal {i} both ends taken, from the ends {on:?} um: arrived {done} standing {still} ticks {ticks}", l.kind, show(l.id), l.width);
                }
            }
        }
    }
    for (k, r) in tally { println!("RDT T total {k}: pairs {} arrived {} standing {} ended {} longest {} ticks, no fit {}", r[0], r[1], r[2], r[3], r[4], r[5]); }
}
