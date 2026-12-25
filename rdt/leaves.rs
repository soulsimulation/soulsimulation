
/// RdT2: somebody by each end who stands `off` from it and goes away after `t` ticks (one of them, or both).
#[test]
fn rdt_stayers_who_leave() {
    use sim::links::turns::narrow;
    let (t0, _) = town();
    let links: Vec<_> = t0.buildings.iter().flat_map(|b| b.links.iter())
        .filter(|l| l.ends.iter().all(Option::is_some) && l.blocked.is_none() && narrow(l)).cloned().collect();
    let mut words: BTreeMap<String, usize> = BTreeMap::new();
    let nobody = i64::MAX;
    let mut plans: Vec<(i64, [i64; 2], usize)> = Vec::new();
    for off in [150_000i64, 200_000, 300_000, 400_000, 500_000, 600_000, 800_000] { plans.push((off, [nobody; 2], 1)); }
    for s in [2i64, 5, 8, 10, 12, 14, 15, 16, 18, 20, 25, 30, 45] {
        plans.push((300_000, [s * 20, s * 20], 1));
        plans.push((300_000, [s * 20, nobody], 1));
        plans.push((300_000, [nobody, s * 20], 1));
        plans.push((300_000, [s * 20, s * 20], 3));
    }
    for (off, leave, each) in plans {
        let (mut pairs, mut came, mut still, mut told, mut longest, mut whens) = (0, 0, 0, 0, 0, Vec::new());
        for l in &links {
            let e = [l.ends[0].unwrap(), l.ends[1].unwrap()];
            let place = |t: &Town, n: Id, p: Vec3, who: u64| t.surfaces.get(&n)
                .and_then(|s| s.place(id(who), Frame { node: n, slot: None }, p, Quat::IDENTITY).ok())
                .filter(|b| dist(b.pose.position, p) < 100_000);
            let side = |e: &sim::links::End| [(1i64, 0i64), (0, 1), (-1, 0), (0, -1)].into_iter().find(|(x, z)| {
                let m = e.middle();
                [off, 1_500_000, 2_200_000, 2_900_000].iter().all(|r| place(&t0, e.floor, Vec3::new(m.x + x * r, m.y, m.z + z * r), 0).is_some())
            });
            let (Some(a), Some(b)) = (side(&e[0]), side(&e[1])) else { continue };
            let (mut t, _) = town();
            let mut c = Runner::new(TICK);
            let mut lad = Ladder::new();
            let at = |k: usize, r: i64| { let m = e[k].middle(); let (x, z) = [a, b][k]; Vec3::new(m.x + x * r, m.y, m.z + z * r) };
            for k in 0..2 {
                let body = place(&t, e[k].floor, at(k, off), 50 + k as u64).unwrap();
                c.add_body(humanoid(), body).expect("a body");
                c.stay(id(50 + k as u64));
            }
            let mut ok = true;
            let mut who = Vec::new();
            for n in 0..each {
                for k in 0..2 {
                    let w = 1 + (n * 2 + k) as u64;
                    let body = place(&t, e[k].floor, at(k, 1_500_000 + n as i64 * 700_000), w).unwrap();
                    let goal = at(1 - k, 1_500_000 + n as i64 * 700_000);
                    let Ok(legs) = walk(&mut c, &mut t, body, SPEED, e[1 - k].floor, goal) else { ok = false; break };
                    if !legs.iter().any(|g| g.link == Some(l.id)) { ok = false; break }
                    lad.add(id(w), id(w), SPEED, e[1 - k].floor, goal, legs);
                    who.push(w);
                }
                if !ok { break }
            }
            if !ok { continue }
            let mut ticks = 0i64;
            while ticks < 6_000 && !lad.done(&c) {
                for k in 0..2 {
                    if ticks == leave[k] { let b = id(50 + k as u64); c.staying.remove(&b); c.controller.remove(b); c.forget(b); c.fields.remove(&b); }
                }
                lad.step(&mut c, &mut t).expect("steps");
                ticks += 1;
            }
            pairs += 1;
            came += who.iter().filter(|w| arrived(&c, id(**w)).is_some()).count();
            still += who.iter().filter(|w| c.running(id(**w))).count();
            longest = longest.max(ticks);
            for r in &lad.log {
                if let Rung::Ended { detail, .. } = &r.rung {
                    told += 1;
                    whens.push(r.at / 1_000_000);
                    let d: String = detail.chars().filter(|c| !c.is_ascii_digit()).collect();
                    let d = d.split(';').next().unwrap().split('(').next().unwrap().to_owned();
                    *words.entry(d).or_default() += 1;
                }
            }
        }
        whens.sort();
        let s = |v: i64| if v == nobody { "stays".to_owned() } else { format!("{}s", v / 20) };
        println!("RDT L off {} leave {} {} each {each}: scenes {pairs} arrived {came} standing {still} told {told} at {whens:?} s, longest {longest} ticks", off / 1000, s(leave[0]), s(leave[1]));
    }
    for (w, n) in words { println!("RDT L words {n}: {w}"); }
}
