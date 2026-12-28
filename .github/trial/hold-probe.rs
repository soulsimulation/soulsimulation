//! PRIVATE probe, never committed to main: what a drive's search costs on a template's ground.
//! drive-probe <facts.json> <kinds dir> <rounds> <near m> <bodies about> <x,z,yaw:x,z> ...
//! Each case alone, `rounds` times; then all of them at once by turns, as the way thread takes them.
#![allow(clippy::disallowed_methods)]
use replica::pose::Vec3;
use sim::courses::driven::{Found, Ground, Make, Pose, Search};
use sim::ground::scene::Solid;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counts;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        MOST.fetch_max(LIVE.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALL: Counts = Counts;

fn cpu() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split(' ').next().and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read_to_string(&a[0]).unwrap();
    let im = import_eden::load(&text).unwrap();
    let mut kinds = Vec::new();
    walk_gate::read_entries(std::path::Path::new(&a[1]), &mut kinds).unwrap();
    let _ = import_eden::clear_stand_points(&im, &mut kinds);
    let rounds: usize = a[2].parse().unwrap();
    let near: f64 = a[3].parse().unwrap();
    let (world, ground) = (im.nodes["world"], im.nodes["ground"]);
    let header = import_eden::header(world, &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let g = im.tree.handle(ground).unwrap();
    let mm = |v: &replica::encode::Value| match v {
        replica::encode::Value::Uint(n) => Some(*n as i64 * 1000),
        replica::encode::Value::Nint(n) => Some(-(*n as i64) * 1000 - 1000),
        _ => None,
    };
    let roads: std::sync::Arc<[sim::courses::driven::Road]> = if std::env::var_os("NOROADS").is_some() { Default::default() } else {
        im.tree.children(g).unwrap_or(&[]).iter().filter_map(|&h| {
            let n = im.tree.node(h)?;
            let says = replica::road::read(n.fields().get(&replica::road::F_ROAD)?).ok()??;
            let replica::encode::Value::Array(rows) = n.fields().get(&sim::ground::scene::F_LINE)? else { return None };
            let x = sim::ground::scene::xform_to(&im.tree, h, g).ok()?;
            let line = rows.iter().map(|r| {
                let replica::encode::Value::Array(r) = r else { return None };
                let p = x.point(Vec3::new(mm(r.first()?)?, 0, mm(r.get(1)?)?)).ok()?;
                Some([p.x, p.z])
            }).collect::<Option<Vec<_>>>()?;
            Some(sim::courses::driven::Road { line, wide: n.fields().get(&sim::ground::scene::F_LINE_WIDTH).and_then(mm).unwrap_or(0), both: says.both, left: says.left })
        }).collect::<Vec<_>>().into()
    };
    println!("{} roads", roads.len());
    let stood = im.nodes.get("e_0ca0ca01").copied();
    let mut town = sim::walk::town::Town::new(im.tree, ground, sim::links::Doors::new(header, im.rules, next)).unwrap();
    town.set_entry(Vec3::ZERO);
    let (surface, tops) = town.open_ground().unwrap();
    // The thing itself, standing in the walkers' ground, as the engine asks for its way.
    let own = stood.map(|id| worldd::places::footprint(&town.tree, id, town.ground)).unwrap_or_default();
    let near_own = match (stood, own.first()) {
        (Some(id), Some(r)) => {
            let far = 1_000_000;
            let on = |k: usize| (r.iter().map(|p| p[k]).min().unwrap() - far, r.iter().map(|p| p[k]).max().unwrap() + far);
            let ((x0, x1), (z0, z1)) = (on(0), on(1));
            let mut near = town.ground_solids_near([x0, z0, x1, z1], id);
            near.retain(|b| sim::ground::blocks(b.y0, b.y1, true, 0));
            near
        }
        _ => Vec::new(),
    };
    let faces = stood.and_then(|id| {
        let place = town.tree.node(town.tree.handle(id)?)?.place()?;
        let front = place.orientation.rotate(Vec3::new(1 << 20, 0, 0)).ok()?;
        sim::activity::places::yaw_of(front.x, front.z).ok()
    });
    println!("faces {faces:?}, own {own:?}, {} near it", near_own.len());
    let car = Make::new(
        &[Solid { ring: [[-850_000, -1_850_000], [850_000, -1_850_000], [850_000, 1_850_000], [-850_000, 1_850_000]], y0: 0, y1: 1_400_000, loose: false, lying: false }],
        vec![[1_200_000, 150_000], [-1_200_000, 150_000], [1_200_000, -750_000], [-1_200_000, -750_000]],
        Some(4_500_000), 9_000_000).unwrap();
    let bodies: usize = a[4].parse().unwrap();
    // Bodies strewn over the ground, the same each time: none within 3 m of where a case begins.
    let mut dice = 7u64;
    let mut roll = |far: i64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice % (2 * far) as u64) as i64 - far
    };
    let um = |v: f64| (v * 1e6) as i64;
    let read = |case: &str| {
        let (f, t) = case.split_once(':').unwrap();
        let n = |s: &str| -> Vec<f64> { s.split(',').map(|v| v.parse().unwrap()).collect() };
        let (f, t) = (n(f), n(t));
        (Pose { at: [um(f[0]), um(f[1])], yaw: faces.unwrap_or(um(f[2]) / 1000) }, [um(t[0]), um(t[1])])
    };
    let cases: Vec<(String, Pose, [i64; 2])> = a[5..].iter().map(|c| { let (f, t) = read(c); (c.clone(), f, t) }).collect();
    let mut about = Vec::new();
    while about.len() < bodies {
        let p = [55_000_000 + roll(45_000_000), 15_000_000 + roll(50_000_000)];
        if surface.holds(p) && cases.iter().all(|(_, f, _)| (p[0] - f.at[0]).abs().max((p[1] - f.at[1]).abs()) > 3_000_000) {
            about.push((p, 380_000));
        }
    }
    let new = |from: Pose, to: [i64; 2]| {
        let g = Ground { surface: surface.clone(), tops: tops.clone(), own: own.clone(), near: near_own.clone(), about: about.clone(), from: Some((from.at, car.reach() + 1_000_000)), roads: roads.clone() };
        let s = Search::new(g, car.clone(), from, to).asks_room();
        if near > 0.0 { s.near(um(near), Vec::new().into()) } else { s }
    };
    let said = |found: &Found| match found {
        Found::Way(w) => { let e = w[w.len() - 1]; format!("WAY {} poses, ends ({:.2}, {:.2})", w.len(), e.at[0] as f64 / 1e6, e.at[1] as f64 / 1e6) }
        o => format!("{o:?}"),
    };
    // How long the thread is held where whoever steers waits no longer: each case cut off at `rounds` moments of its search.
    let mut all = Vec::new();
    for (case, from, to) in &cases {
        let mut s = new(*from, *to);
        let mut turns = 0u64;
        while s.go(8).is_none() { turns += 1; }
        let mut held = Vec::new();
        for k in 1..=rounds as u64 {
            let mut s = new(*from, *to);
            let ended = (0..turns * k / (rounds as u64 + 1)).any(|_| s.go(8).is_some());
            if ended { continue; }
            let one = cpu();
            let found = s.so_far();
            held.push((cpu() - one) / 1000);
            all.push((cpu() - one) / 1000);
            if k == rounds as u64 { println!("{case}: {turns} turns, held {held:?} us, last {}", said(&found).chars().take(60).collect::<String>()); }
        }
    }
    all.sort_unstable();
    println!("HELD {} cuts: middle {} us, most {} us", all.len(), all.get(all.len() / 2).unwrap_or(&0), all.last().unwrap_or(&0));
    // Fourteen searches going by turns, all cut off in one moment.
    for turns in [100, 300, 800, 2000] {
        let mut many: Vec<_> = (0..14).map(|k| { let (_, f, t) = &cases[k % cases.len()]; Some(new(*f, *t)) }).collect();
        for _ in 0..turns { for m in &mut many { if m.as_mut().is_some_and(|s| s.go(8).is_some()) { *m = None; } } }
        let left = many.iter().flatten().count();
        let (one, clock) = (cpu(), Instant::now());
        for m in many.iter_mut().flatten() { let _ = s_far(m); }
        println!("TOGETHER after {turns} turns each: {left} still going, all answered in {} us cpu, {} us", (cpu() - one) / 1000, clock.elapsed().as_micros());
    }
}
fn s_far(s: &mut Search) -> Found { s.so_far() }
