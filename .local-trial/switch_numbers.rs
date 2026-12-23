//! Trial only (#9127, point 4): the whole-body check off and on, side by side in one process, on the exported worlds.
#![allow(clippy::all, clippy::disallowed_methods, dead_code)]
mod common;

use common::yard::moved_all;
use import_eden::{F_DEF, F_SOLIDS};
use replica::effects::Part;
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use sim::edit::safety::{Known, Who, guard_kept_classes};
use sim::links::last_way::{kept_ways, own_ways};
use sim::links::{Building, End, Kind};
use sim::routes::{ALL, Map};
use sim::walk::town::{Fresh, Rebuilt, Town};
use sim::walk::water::WALKER;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

const OTHERS: [Size; 4] = [Size::Small, Size::Medium, Size::Large, Size::Giant];

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The exported worlds: name and facts.
fn worlds() -> Vec<(String, String)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.local/import-eden");
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .expect("export the worlds first")
        .filter_map(|e| {
            let p = e.ok()?.path();
            let name = p.file_name()?.to_str()?.strip_suffix(".facts.json")?.to_owned();
            Some((name, std::fs::read_to_string(&p).ok()?))
        })
        .collect();
    out.sort();
    out
}

/// A world as a town with every class prepared: how long the standard class took, and all of them.
fn open(text: &str, room: bool) -> (Town, f64, f64) {
    let im = import_eden::load(text).expect("the world loads");
    let s = Instant::now();
    let (mut t, _) = common::town_reading(im, b"souls/switch-numbers/1", room);
    let a = ms(s);
    t.prepare_classes(OTHERS).expect("the classes");
    (t, a, ms(s))
}

fn sized(t: &Town) -> Vec<(Size, &Map, &[Building])> {
    let mut v = vec![(Size::Standard, &t.map, t.buildings.as_slice())];
    v.extend(t.class_maps());
    v.sort_by_key(|(s, _, _)| *s);
    v
}

fn def(t: &Town, id: Id) -> String {
    match t
        .tree
        .handle(id)
        .and_then(|h| t.tree.node(h))
        .and_then(|n| n.fields().get(&F_DEF))
    {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "?".into(),
    }
}

/// What is on the list at a start, how long it takes, and what the check refuses.
fn list(world: &str, off: &Town, on: &Town) {
    let s = Instant::now();
    let all: Vec<_> = sized(on)
        .into_iter()
        .map(|(size, _, bs)| (size, bs, kept_ways(bs), own_ways(&on.tree, bs).expect("read")))
        .collect();
    let took = ms(s);
    println!("LIST {world}: made in {took:.1} ms for {} classes", all.len());
    let refused = |bs: &[Building]| {
        let of = bs.iter().flat_map(|b| &b.links);
        of.filter(|l| l.blocked == Some("link-no-room")).count()
    };
    for ((size, bs, kept, own), (_, _, was)) in all.iter().zip(sized(off)) {
        println!(
            "LIST {world} {size:?}: {} things with crossings, {} crossings; {} kept, {} through their own thing; no \
             room {} (off {})",
            bs.len(),
            bs.iter().map(|b| b.links.len()).sum::<usize>(),
            kept.len(),
            own.len(),
            refused(*bs),
            refused(was),
        );
        for w in kept.iter().chain(own).take(12) {
            println!("KEPT {world} {size:?} {}: {w}", def(on, w.thing));
        }
    }
}

fn who(k: u64, node: Id, at: [i64; 3], has: u8) -> Who {
    Who {
        soul: common::id(100_000 + k),
        body: common::id(500_000 + k),
        pose: Pose {
            frame: Frame { node, slot: None },
            position: Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: node,
                height: 0,
            },
        },
        has,
        crossing: None,
        rise: None,
        held_at: None,
    }
}

/// Up to three places to stand on each floor, by class: one on each of its first pieces.
type Spots = BTreeMap<Size, BTreeMap<Id, Vec<[i64; 3]>>>;

fn spots(t: &Town) -> Spots {
    let mut out = Spots::new();
    for (size, map, _) in sized(t) {
        let mut by: BTreeMap<Id, Vec<[i64; 3]>> = BTreeMap::new();
        for q in 0..map.counts().0 as u32 {
            let at = map.patch_of(q);
            if at.square.is_some() || map.water_of(q).is_some() {
                continue;
            }
            let here = by.entry(at.node).or_default();
            if here.len() < 3
                && let Some(p) = map.standing(q).into_iter().next()
            {
                here.push(p);
            }
        }
        out.insert(size, by);
    }
    out
}

/// Bodies on each of `floors`, by class, one that climbs and one that only walks at each place.
fn upstairs(spots: &Spots, floors: &BTreeSet<Id>) -> BTreeMap<Size, Vec<Who>> {
    let mut out = BTreeMap::new();
    for (size, by) in spots {
        let mut k = 0;
        let mut here = Vec::new();
        for f in floors {
            for p in by.get(f).into_iter().flatten() {
                for has in [ALL, WALKER] {
                    here.push(who(k, *f, *p, has));
                    k += 1;
                }
            }
        }
        out.insert(*size, here);
    }
    out
}

type Verdicts = BTreeMap<Size, Vec<(Id, &'static str)>>;

/// The edit judged as the checker judges it: how long, the verdicts by class, and what was built.
fn judged(t: &Town, known: &Known, p: &Part, who: &BTreeMap<Size, Vec<Who>>) -> (f64, Verdicts, Rebuilt) {
    let s = Instant::now();
    let (standard, mut by, r) =
        guard_kept_classes(&t.tree, &t.doors.header, p, known, OTHERS).expect("the guard");
    let took = ms(s);
    by.insert(Size::Standard, standard);
    let v = by
        .iter()
        .map(|(size, g)| {
            let here = who.get(size).map(|w| w.as_slice()).unwrap_or_default();
            let said: Vec<(Id, &'static str)> = g.judge(here).into_iter().map(|u| (u.soul, u.name)).collect();
            (*size, said)
        })
        .collect();
    (took, v, r)
}

/// The kept crossings of `thing` as the edit leaves them for `size`.
fn after(r: &Rebuilt, size: Size, thing: Id) -> String {
    let fresh = match size {
        Size::Standard => Some(&r.fresh),
        _ => r.class(size),
    };
    let bs = match fresh {
        Some(Fresh::Squares(_, _, bs)) | Some(Fresh::Buildings(bs)) => bs,
        Some(Fresh::Whole(_)) => return "built whole".into(),
        None => return "no class".into(),
    };
    let Some((b, _)) = bs.iter().find(|(b, _)| b.thing == thing) else {
        return "not read again".into();
    };
    let kept: Vec<String> = b
        .links
        .iter()
        .filter_map(|l| Some(format!("{:?} {} mm", l.kind, l.kept? / 1000)))
        .collect();
    let refused = b.links.iter().filter(|l| l.blocked == Some("link-no-room"));
    format!("kept [{}], {} refused for room", kept.join(", "), refused.count())
}

/// `node` moved by (`dx`, `dz`) µm where it stands; none for one in a slot.
fn by(t: &Town, node: Id, dx: i64, dz: i64) -> Option<Pose> {
    let n = t.tree.node(t.tree.handle(node)?)?;
    if n.slot().is_some() {
        return None;
    }
    let p = n.place()?;
    Some(Pose {
        frame: Frame {
            node: n.parent()?,
            slot: None,
        },
        position: Vec3::new(p.position.x + dx, p.position.y, p.position.z + dz),
        orientation: p.orientation,
        support: p.support,
    })
}

/// The half sizes and the top of a thing's boxes, mm, the largest of each.
fn size_of(t: &Town, id: Id) -> Option<[i64; 3]> {
    let n = t.tree.node(t.tree.handle(id)?)?;
    let Some(Value::Array(rows)) = n.fields().get(&F_SOLIDS) else {
        return None;
    };
    let int = |v: &Value| match v {
        Value::Uint(v) => *v as i64,
        Value::Nint(v) => -1 - *v as i64,
        _ => 0,
    };
    let mut out = [0; 3];
    for r in rows {
        let Value::Array(r) = r else { return None };
        let at = |k: usize| r.get(k).map_or(0, int);
        out[0] = out[0].max(at(0).abs() + at(2));
        out[1] = out[1].max(at(1).abs() + at(3));
        out[2] = out[2].max(at(6));
    }
    (!rows.is_empty()).then_some(out)
}

/// The things with boxes at most 2 m from their middle and nothing on them, that stand on `on` or, with none, anywhere.
fn small(t: &Town) -> Vec<Id> {
    let mut out = Vec::new();
    let mut stack = vec![t.tree.root()];
    while let Some(h) = stack.pop() {
        let kids = t.tree.children(h).unwrap_or(&[]);
        stack.extend(kids.iter().rev().copied());
        let Some(n) = t.tree.node(h) else { continue };
        if kids.is_empty()
            && size_of(t, n.id()).is_some_and(|[x, z, _]| x <= 2_000 && z <= 2_000)
            && by(t, n.id(), 0, 0).is_some()
        {
            out.push(n.id());
        }
    }
    out
}

/// Where a lamp is put about the end `e` of a crossing `wide` µm wide.
fn about(e: &End, wide: i64) -> Vec<(&'static str, Vec3)> {
    let m = e.middle();
    let (dx, dz) = ((e.b.x - e.a.x) as f64, (e.b.z - e.a.z) as f64);
    let len = (dx * dx + dz * dz).sqrt();
    let (ux, uz) = if len < 1_000.0 { (1.0, 0.0) } else { (dx / len, dz / len) };
    let at = |along: f64, out: f64| {
        let mm = |v: f64| (v / 1000.0).round() as i64 * 1000;
        Vec3::new(
            m.x + mm(ux * along - uz * out),
            m.y,
            m.z + mm(uz * along + ux * out),
        )
    };
    let side = wide as f64 / 2.0 + 200_000.0;
    vec![
        ("beside it, 5 cm off", at(side, 0.0)),
        ("beside it, 5 cm off", at(-side, 0.0)),
        ("beside it, 45 cm off", at(side + 400_000.0, 0.0)),
        ("beside it, 45 cm off", at(-side - 400_000.0, 0.0)),
        ("in line, 50 cm from its end", at(0.0, 500_000.0)),
        ("in line, 50 cm from its end", at(0.0, -500_000.0)),
    ]
}

#[derive(Default)]
struct Tally {
    of: BTreeMap<(Size, String, &'static str), usize>,
    lines: usize,
    times: [Vec<f64>; 2],
}

impl Tally {
    /// One edit judged with the check off and on.
    #[allow(clippy::too_many_arguments)]
    fn edit(
        &mut self,
        world: &str,
        what: &str,
        towns: [&Town; 2],
        known: [&Known; 2],
        spots: &Spots,
        thing: Id,
        floors: &BTreeSet<Id>,
        moved: Id,
        to: Pose,
    ) {
        let p = moved_all(towns[0], &[(moved, to)]);
        let who = upstairs(spots, floors);
        let (a, off, _) = judged(towns[0], known[0], &p, &who);
        let (b, on, r) = judged(towns[1], known[1], &p, &who);
        self.times[0].push(a);
        self.times[1].push(b);
        for size in Size::ALL {
            let (off, on) = (&off[&size], &on[&size]);
            let said = match (off.is_empty(), on.is_empty()) {
                _ if off == on && off.is_empty() => "taken by both",
                _ if off == on => "refused by both, for the same",
                (true, false) => "REFUSED WITH THE CHECK ONLY",
                (false, true) => "refused without it only",
                _ => "refused by both, for others",
            };
            *self.of.entry((size, what.to_owned(), said)).or_default() += 1;
            if off != on && self.lines < 60 {
                self.lines += 1;
                let only: Vec<_> = on.iter().filter(|u| !off.contains(u)).take(3).collect();
                println!(
                    "DIFF {world} {size:?} {}: {} ({}) {what}, to {:?} on {}: {said}: {} bodies, {only:?}; after: {}",
                    def(towns[1], thing),
                    def(towns[1], moved),
                    size_of(towns[1], moved).map_or(String::new(), |s| format!("{s:?}")),
                    [to.position.x / 1000, to.position.y / 1000, to.position.z / 1000],
                    if to.frame.node == towns[1].ground { "the ground" } else { "a floor" },
                    on.len(),
                    after(&r, size, thing),
                );
            }
        }
    }

    fn told(&mut self, world: &str) {
        for ((size, what, said), n) in &self.of {
            println!("EDITS {world} {size:?} {what}: {said}: {n}");
        }
        for (k, arm) in ["off", "on"].iter().enumerate() {
            println!("TIME {world} one thing moved, five classes, the check {arm}: {}", dist(&mut self.times[k]));
        }
    }
}

fn dist(v: &mut [f64]) -> String {
    if v.is_empty() {
        return "none".into();
    }
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
    format!("{} of them, middle {:.1} ms, p90 {:.1}, worst {:.1}", v.len(), at(0.5), at(0.9), v[v.len() - 1])
}

/// Ordinary edits by the crossings: what stands within 2.5 m of one moved 0.3 m, and a small thing put about its ends.
fn by_the_stairs(world: &str, off: &Town, on: &Town, most: Duration) {
    let known = [&Known::of(off), &Known::of(on)];
    let (towns, spots) = ([off, on], spots(off));
    let things = small(off);
    // What has a kept crossing for any class first, then flights, then steps.
    let kept: BTreeSet<Id> = sized(on)
        .into_iter()
        .flat_map(|(_, _, bs)| kept_ways(bs))
        .map(|w| w.thing)
        .collect();
    let mut links = Vec::new();
    for b in &off.buildings {
        for l in &b.links {
            let walked = matches!(l.kind, Kind::Stairs | Kind::Ramp | Kind::Ladder | Kind::Step);
            if let (true, None, [Some(e), Some(f)]) = (walked, l.blocked, &l.ends) {
                let first = (!kept.contains(&b.thing), l.kind == Kind::Step);
                links.push((first, b, l, [e, f]));
            }
        }
    }
    links.sort_by_key(|(first, _, l, _)| (*first, l.id));
    let steps = links.iter().filter(|l| l.0.1).count();
    println!("NEAR {world}: {} flights and ladders, {steps} steps, {} things with a kept one, {} small things", links.len() - steps, kept.len(), things.len());
    let lamp = things
        .iter()
        .copied()
        .filter(|&t| size_of(off, t).is_some_and(|[x, z, y]| x <= 150 && z <= 150 && y >= 300))
        .max_by_key(|&t| (def(off, t).contains("lamp"), size_of(off, t)));
    let Some(lamp) = lamp else {
        println!("NEAR {world}: no thing the size of a lamp");
        return;
    };
    println!("NEAR {world}: the lamp is a {} {:?}", def(off, lamp), size_of(off, lamp));
    let place: BTreeMap<Id, Pose> = things.iter().filter_map(|&t| Some((t, by(off, t, 0, 0)?))).collect();
    let mut tally = Tally::default();
    let start = Instant::now();
    let mut done = 0;
    for (_, b, l, ends) in &links {
        if start.elapsed() > most {
            break;
        }
        done += 1;
        let mut floors: BTreeSet<Id> = b.floors.keys().copied().collect();
        floors.extend(ends.iter().map(|e| e.floor).filter(|&f| f != off.ground));
        let kind = match l.kind {
            Kind::Step => "a step",
            Kind::Ladder => "a ladder",
            _ => "a flight",
        };
        for e in ends {
            for (at, p) in about(e, l.width) {
                let to = Pose {
                    frame: Frame { node: e.floor, slot: None },
                    position: p,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface { surface: e.floor, height: 0 },
                };
                tally.edit(world, &format!("a lamp by {kind}, {at}"), towns, known, &spots, b.thing, &floors, lamp, to);
            }
            // What stands there already: the four nearest.
            let m = e.middle();
            let mut near: Vec<(i64, Id)> = place
                .iter()
                .filter(|(t, p)| p.frame.node == e.floor && **t != b.thing)
                .map(|(t, p)| ((p.position.x - m.x).abs().max((p.position.z - m.z).abs()), *t))
                .filter(|(d, _)| *d <= 2_500_000)
                .collect();
            near.sort();
            for (k, (_, t)) in near.into_iter().take(4).enumerate() {
                let (dx, dz) = [(300_000, 0), (0, 300_000), (-300_000, 0), (0, -300_000)][k];
                let to = by(off, t, dx, dz).unwrap();
                tally.edit(world, &format!("what stands by {kind} moved 30 cm"), towns, known, &spots, b.thing, &floors, t, to);
            }
        }
    }
    println!("NEAR {world}: {done} of {} crossings asked in {:.0} s", links.len(), start.elapsed().as_secs_f64());
    tally.told(world);
}

/// One commit timed with the check off and on: the guard for the standard class alone and for all five (the middle of
/// five), and the install, which is the clock's.
fn cost(towns: [&mut Town; 2], to: &[(Id, Pose)]) -> [[f64; 3]; 2] {
    let part = moved_all(&*towns[0], to);
    towns.map(|t| {
        let (mut alone, mut all, mut last) = (Vec::new(), Vec::new(), None);
        {
            let known = Known::of(&*t);
            for _ in 0..5 {
                let s = Instant::now();
                let one = guard_kept_classes(&t.tree, &t.doors.header, &part, &known, []).expect("the guard");
                alone.push(ms(s));
                drop(one);
                let s = Instant::now();
                let (_, _, r) = guard_kept_classes(&t.tree, &t.doors.header, &part, &known, OTHERS).expect("the guards");
                all.push(ms(s));
                last = Some(r);
            }
        }
        let s = Instant::now();
        if let Err(e) = t.install(last.unwrap(), &part) {
            println!("COST not installed: {}: {}", e.name, e.detail);
        }
        let put = ms(s);
        alone.sort_by(f64::total_cmp);
        all.sort_by(f64::total_cmp);
        [alone[2], all[2], put]
    })
}

fn costs(world: &str, off: &mut Town, on: &mut Town) {
    let things = small(off);
    // By building: the small things on its floors.
    let mut inside: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    let floor_of: BTreeMap<Id, Id> = off.buildings.iter().flat_map(|b| b.floors.keys().map(move |f| (*f, b.thing))).collect();
    let mut outside = Vec::new();
    for &t in &things {
        let on = by(off, t, 0, 0).unwrap().frame.node;
        match floor_of.get(&on) {
            Some(b) => inside.entry(*b).or_default().push(t),
            None => outside.push(t),
        }
    }
    let mut houses: Vec<(usize, Id)> = off
        .buildings
        .iter()
        .filter(|b| b.links.iter().any(|l| l.kind == Kind::Stairs))
        .filter(|b| by(off, b.thing, 0, 0).is_some_and(|p| p.frame.node == off.ground))
        .map(|b| (inside.get(&b.thing).map_or(0, Vec::len), b.thing))
        .collect();
    houses.sort();
    houses.reverse();
    let mut full: Vec<Vec<Id>> = inside.into_values().collect();
    full.sort_by_key(|v| std::cmp::Reverse(v.len()));
    println!(
        "COST {world}: {} small things, {} houses with a flight on the ground, the fullest things hold {:?}",
        things.len(),
        houses.len(),
        full.iter().take(5).map(Vec::len).collect::<Vec<_>>()
    );
    let spread = |from: &[Id], n: usize, k: usize| -> Vec<Id> {
        let step = (from.len() / n.max(1)).max(1);
        from.iter().copied().skip(k).step_by(step).take(n).collect()
    };
    let mut jobs: Vec<(&str, Vec<Id>, i64)> = Vec::new();
    for t in spread(&full.iter().flatten().copied().collect::<Vec<_>>(), 16, 0) {
        jobs.push(("1 thing on a floor", vec![t], 100_000));
    }
    for t in spread(&outside, 16, 1) {
        jobs.push(("1 thing elsewhere", vec![t], 100_000));
    }
    for v in full.iter().take(4) {
        jobs.push(("up to 40 things in one house", v.iter().copied().take(40).collect(), 50_000));
    }
    for k in 0..3 {
        jobs.push(("40 things all over", spread(&things, 40, k), 50_000));
    }
    jobs.push(("200 things all over", spread(&things, 200, 3), 50_000));
    for (_, h) in houses.iter().take(3) {
        jobs.push(("a house with all in it", vec![*h], 1_000_000));
    }
    let mut out: BTreeMap<&str, [[Vec<f64>; 3]; 2]> = BTreeMap::new();
    for (what, ids, d) in jobs {
        let to: Vec<(Id, Pose)> = ids.iter().filter_map(|&t| Some((t, by(off, t, d, 0)?))).collect();
        let n = to.len();
        let done = catch_unwind(AssertUnwindSafe(|| cost([&mut *off, &mut *on], &to)));
        let Ok(got) = done else {
            println!("COST {world} {what}: failed");
            return;
        };
        if n > 1 || what.starts_with("a house") {
            println!("COST {world} {what} ({n}): off {:.1?} ms, on {:.1?} ms (one class, five, the install)", got[0], got[1]);
        }
        let v = out.entry(what).or_default();
        for a in 0..2 {
            for k in 0..3 {
                v[a][k].push(got[a][k]);
            }
        }
    }
    for (what, mut v) in out {
        for (a, arm) in ["off", "on"].iter().enumerate() {
            for (k, part) in ["one class", "five classes", "the install"].iter().enumerate() {
                println!("COSTS {world} {what}, {part}, the check {arm}: {}", dist(&mut v[a][k]));
            }
        }
    }
}

#[test]
#[ignore = "trial only"]
fn switch_numbers() {
    for (world, text) in worlds() {
        let big = world.starts_with("eden-2026") || world.starts_with("mars-two");
        let run = catch_unwind(AssertUnwindSafe(|| {
            let (mut off, a, b) = open(&text, false);
            let (mut on, c, d) = open(&text, true);
            println!(
                "OPEN {world}: the check off {a:.0} ms, {b:.0} with every class; on {c:.0} ms, {d:.0} with every class"
            );
            list(&world, &off, &on);
            by_the_stairs(&world, &off, &on, Duration::from_secs(if big { 300 } else { 60 }));
            if big {
                costs(&world, &mut off, &mut on);
            }
        }));
        if run.is_err() {
            println!("FAILED {world}");
        }
    }
}
