//! TRIAL ONLY (#6499): what a served build looks like, read from its log once it is done. Prints lines starting "CREW".
use super::*;
use replica::effects::{Body, Change, TransferRec, read_id};
use sim::activity::carry::grips;
use std::collections::BTreeSet;

fn micros(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Uint(n)) => *n as i64,
        _ => 0,
    }
}
fn far(a: Vec3, b: Vec3) -> i64 {
    (((a.x - b.x) as f64).hypot((a.z - b.z) as f64) / 1000.) as i64
}
fn sec(t: i64) -> f64 {
    t as f64 / 1e6
}

struct Fit {
    child: Id,
    from: i64,
    until: i64,
    bodies: Vec<Id>,
    /// When, the node, the feet of those who held it as the fit began.
    at: Vec<(i64, Vec3, Vec<Vec3>)>,
}

/// `labels`: each part and what it is called; `members`: the bodies, in join order; `site`: the build's middle.
pub fn print(w: &Seeded, tag: &str, labels: &BTreeMap<Id, String>, members: &[Id], site: Vec3) {
    let mut feet = BTreeMap::<Id, Vec3>::new();
    let mut face = BTreeMap::<Id, Quat>::new();
    let mut now = 0i64;
    let mut held_by: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
    let mut load_of: BTreeMap<Id, Id> = BTreeMap::new();
    let mut fits: BTreeMap<Id, Fit> = BTreeMap::new();
    let mut seated: BTreeSet<Id> = BTreeSet::new();
    let (mut first, mut done) = (None, None);
    let mut busy: BTreeMap<Id, i64> = BTreeMap::new();
    let mut idle: BTreeMap<Id, i64> = BTreeMap::new();
    let mut longest: BTreeMap<Id, (i64, i64)> = BTreeMap::new();
    let mut order: Vec<(i64, Id, Vec<Id>)> = Vec::new();
    let mut walked: BTreeMap<Id, i64> = BTreeMap::new();
    let mut near: BTreeMap<(Id, Id, bool), i64> = BTreeMap::new();
    let mut said = 0;
    let mut node = BTreeMap::<Id, (Vec3, Quat)>::new();
    // Where each thing was last put: in what, and how it lies there.
    let mut lies = BTreeMap::<Id, replica::pose::Pose>::new();
    let who = |b: &Id| {
        members
            .iter()
            .position(|m| m == b)
            .map_or("?".to_owned(), |k| format!("m{k}"))
    };
    let name = |l: &Id| labels.get(l).cloned().unwrap_or_else(|| "?".to_owned());
    for p in logged_all(w) {
        let was = now;
        if let Some(Value::Uint(n)) = p.rest.get(&answers::TICK) {
            now = *n as i64 * TICK_US;
        }
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if let Some(old) = feet.insert(id, pose.position) {
                    *walked.entry(id).or_default() += far(old, pose.position);
                }
                face.insert(id, pose.orientation);
            }
        }
        for e in &p.effects {
            if let Body::Transfer(TransferRec::Leave { node, pose, .. }) = &e.body {
                lies.insert(*node, *pose);
            }
        }
        for e in &p.effects {
            if let Body::Changes(cs) = &e.body {
                for c in cs {
                    if let Change::Motion(h) = &c.change {
                        node.insert(h.node, (h.pose.position, h.pose.orientation));
                    }
                    if let Change::Motion(h) = &c.change
                        && let Some(f) = load_of.get(&h.node).and_then(|l| fits.get_mut(l))
                        && f.child == h.node
                        && now <= f.until + TICK_US
                    {
                        let on = f.bodies.iter().filter_map(|b| feet.get(b).copied());
                        let on = on.collect();
                        f.at.push((now, h.pose.position, on));
                    }
                }
            }
            for v in e.events.iter().flatten() {
                let f = &v.fields;
                match v.name.as_str() {
                    "souls:carry-track" => {
                        let (Ok(child), Ok(load)) = (read_id(&f[&1]), read_id(&f[&2])) else {
                            continue;
                        };
                        load_of.insert(child, load);
                        let Value::Text(phase) = &f[&3] else { continue };
                        let phase = phase.as_str();
                        println!("CREW {tag} {:8.2} {} {phase}", sec(now), name(&load));
                        first.get_or_insert(now);
                        if phase == "souls:fit" {
                            let bodies = held_by.get(&child).into_iter().flatten().copied();
                            fits.insert(
                                load,
                                Fit {
                                    child,
                                    from: micros(f.get(&4)),
                                    until: micros(f.get(&5)),
                                    bodies: bodies.collect(),
                                    at: Vec::new(),
                                },
                            );
                        }
                        if matches!(phase, "souls:fitted" | "souls:raised") {
                            seated.insert(load);
                            if seated.len() == labels.len() {
                                done.get_or_insert(now);
                            }
                        }
                    }
                    grips::GRIPS => {
                        let Some(h) = grips::Holds::read(&Value::Map(f.clone())) else {
                            continue;
                        };
                        let Ok(child) = read_id(&f[&1]) else { continue };
                        let on: Vec<Id> = h.holds.iter().map(|x| x.body).collect();
                        if tag.ends_with("stay")
                            && let Some((p, q)) = node.get(&child)
                        {
                            let mm = |v: Vec3| (v.x / 1000, v.y / 1000, v.z / 1000);
                            // A hand is said in the load's own frame, the load in the crew's node.
                            let load = lies.get(&h.load).filter(|l| l.frame.node == child);
                            let there = |v: Vec3| {
                                let l = load?;
                                let v = l.orientation.rotate(v).ok()?;
                                let v = l.position.plus(v).ok()?;
                                Some(mm(p.plus(q.rotate(v).ok()?).ok()?))
                            };
                            let each: Vec<String> = h
                                .holds
                                .iter()
                                .map(|x| {
                                    let at = feet.get(&x.body).map(|f| mm(*f));
                                    let hands = x.hands.map(there);
                                    format!("{} hands {hands:?} feet {at:?}", who(&x.body))
                                })
                                .collect();
                            println!(
                                "CREW {tag} HOLDS {:8.2} {} {} node {:?} mm: {}",
                                sec(now),
                                name(&h.load),
                                h.phase,
                                mm(*p),
                                each.join("; ")
                            );
                        }
                        if h.phase == grips::LIFT {
                            order.push((now, h.load, on.clone()));
                        }
                        let on = if h.phase == grips::RELEASED {
                            Vec::new()
                        } else {
                            on
                        };
                        held_by.insert(child, on.into_iter().collect());
                    }
                    "souls:member-waiting" => {
                        if let Some(Value::Bytes(b)) = f.get(&2)
                            && !b.is_empty()
                        {
                            said += 1;
                            let words = String::from_utf8_lossy(b);
                            println!("CREW {tag} {:8.2} waits {words}", sec(now));
                        }
                    }
                    "souls:activity-left" => {
                        println!("CREW {tag} {:8.2} left {:?}", sec(now), e.envelope.actor);
                    }
                    _ => {}
                }
            }
        }
        if now <= was || first.is_none() {
            continue;
        }
        if done.is_none_or(|d| d == now) {
            let working: BTreeSet<Id> = held_by.values().flatten().copied().collect();
            for m in members {
                if working.contains(m) {
                    *busy.entry(*m).or_default() += now - was;
                    idle.remove(m);
                } else {
                    let since = *idle.entry(*m).or_insert(was);
                    let best = longest.entry(*m).or_default();
                    if now - since > best.1 {
                        *best = (since, now - since);
                    }
                }
            }
        }
        for (i, a) in members.iter().enumerate() {
            for b in &members[i + 1..] {
                if let (Some(p), Some(q)) = (feet.get(a), feet.get(b))
                    && far(*p, *q) < 400
                {
                    *near.entry((*a, *b, done.is_some())).or_default() += now - was;
                }
            }
        }
    }
    for (load, f) in &fits {
        let (Some(a), Some(z)) = (f.at.first(), f.at.last()) else {
            println!("CREW {tag} FIT {} no samples", name(load));
            continue;
        };
        let (mut low, mut moved, mut up) = (0i64, 0i64, 0i64);
        let mut legs = String::new();
        for s in f.at.windows(2) {
            let dt = s[1].0 - s[0].0;
            let steps = s[1].2.iter().zip(&s[0].2);
            let step = steps.map(|(p, q)| far(*p, *q)).max().unwrap_or(0);
            let (level, high) = (far(s[1].1, s[0].1) >= 5, s[1].1.y != s[0].1.y);
            if step >= 5 {
                moved += dt;
                if s[1].1.y < 800_000 {
                    low += dt;
                }
            }
            if high {
                up += dt;
            }
            let k = match (level, high) {
                (true, true) => 'd',
                (true, false) => 'l',
                (false, true) => 'v',
                _ => '.',
            };
            if !legs.ends_with(k) {
                legs.push(k);
            }
        }
        let n = f.at.len() - 1;
        let heights: Vec<i64> = (0..=8).map(|k| f.at[n * k / 8].1.y / 1000).collect();
        println!(
            "CREW {tag} FIT {} by {:?} at {:.2} for {:.2} s; node {} to {} mm high, {} mm on the plan; legs {legs} (v up or down, l level, d both); a carrier walks {:.2} s, {:.2} s of it with the node under 800 mm; height changes {:.2} s; heights {heights:?}",
            name(load),
            f.bodies.iter().map(who).collect::<Vec<_>>(),
            sec(f.from),
            sec(f.until - f.from),
            a.1.y / 1000,
            z.1.y / 1000,
            far(a.1, z.1),
            sec(moved),
            sec(low),
            sec(up)
        );
    }
    for (t, l, by) in &order {
        let by: Vec<_> = by.iter().map(who).collect();
        println!("CREW {tag} LIFT {:8.2} {} by {by:?}", sec(*t), name(l));
    }
    let (start, end) = (first.unwrap_or(0), done.unwrap_or(now));
    println!(
        "CREW {tag} TOTAL first track {:.2} s, last part in {:.2} s, so {:.2} s; parts {} of {}; log ends {:.2} s; waits said {said}",
        sec(start),
        sec(end),
        sec(end - start),
        seated.len(),
        labels.len(),
        sec(now)
    );
    for m in members {
        let best = longest.get(m).copied().unwrap_or_default();
        println!(
            "CREW {tag} WHO {} hands on a part {:.1} s, longest without {:.1} s from {:.1} s, walked {:.1} m",
            who(m),
            sec(busy.get(m).copied().unwrap_or(0)),
            sec(best.1),
            sec(best.0),
            walked.get(m).copied().unwrap_or(0) as f64 / 1000.
        );
    }
    for ((a, b, after), t) in &near {
        let when = match after {
            true => "after the last part",
            false => "while it is built",
        };
        println!(
            "CREW {tag} NEAR {} and {} under 400 mm apart {:.2} s {when}",
            who(a),
            who(b),
            sec(*t)
        );
    }
    for a in members {
        let Some(p) = feet.get(a) else { continue };
        let (dx, dz) = ((site.x - p.x) as f64, (site.z - p.z) as f64);
        let len = dx.hypot(dz).max(1.);
        // A body faces along its own +x.
        let ahead = Vec3::new(1_000_000, 0, 0);
        let f = face.get(a).and_then(|q| q.rotate(ahead).ok());
        let f = f.unwrap_or(Vec3::ZERO);
        let cos = (f.x as f64 * dx + f.z as f64 * dz) / len / 1e6;
        let others: Vec<String> = members
            .iter()
            .filter(|b| *b != a)
            .filter_map(|b| Some(format!("{} {}", who(b), far(*p, *feet.get(b)?))))
            .collect();
        println!(
            "CREW {tag} END {} at ({}, {}) mm from the middle, {:.0} mm off it, faces {:.0} deg away from it; mm to {}",
            who(a),
            (p.x - site.x) / 1000,
            (p.z - site.z) / 1000,
            len / 1000.,
            cos.clamp(-1., 1.).acos().to_degrees(),
            others.join(", ")
        );
    }
}
