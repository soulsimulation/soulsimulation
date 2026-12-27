R=$PWD; gunzip -c .github/l2-walk.mjs > $RUNNER_TEMP/eden.json; export FACTS=$RUNNER_TEMP/eden.json KINDS=$R/content/kinds
git worktree add -q $RUNNER_TEMP/base 3f60883c8842faf8b7ed89847376b6cf171f36c6
one() { cat >> v2/crates/worldd/src/decks/tests/borders.rs <<'T'

struct Trial { w: W, t: Town, ways: Vec<(sim::mover::Body, Id, Vec3)>, doors: Vec<Id> }
fn trial() -> Trial {
    let w = W::on(&std::fs::read_to_string(std::env::var("FACTS").unwrap()).unwrap());
    let t = w.town();
    let mut ends = Vec::new();
    let mut doors = Vec::new();
    for l in t.buildings.iter().flat_map(|b| &b.links) {
        if let Some(d) = l.door { doors.push(d); }
        for e in l.ends.iter().flatten() { ends.push((e.floor, e.middle())); }
    }
    doors.sort(); doors.dedup();
    let mut ways = Vec::new();
    let n = ends.len();
    for k in 0..400usize {
        let (a, b) = (ends[(k * 7919) % n], ends[(k * 104_729 + 13) % n]);
        let who = Id::new(Scope([0x5e; 16]), k as u64 + 1).unwrap();
        let frame = replica::pose::Frame { node: a.0, slot: None };
        let Some(s) = t.surfaces.get(&a.0) else { continue };
        let Ok(body) = s.place(who, frame, a.1, Quat::IDENTITY) else { continue };
        ways.push((body, b.0, b.1));
    }
    println!("TIME {} doors, {} ends, {} ways", doors.len(), n, ways.len());
    Trial { w, t, ways, doors }
}
fn run(name: &str, x: &mut Trial) -> Vec<Option<usize>> {
    let mut best = Vec::new();
    let mut out = Vec::new();
    for _ in 0..5 {
        out.clear();
        let mut each = Vec::new();
        for (b, node, p) in &x.ways {
            let t = std::time::Instant::now();
            let r = x.t.plan(b, *node, *p);
            each.push(t.elapsed().as_nanos() as u64 / 1000);
            out.push(r.ok().map(|l| l.len()));
        }
        if best.is_empty() { best = each } else { for (a, b) in best.iter_mut().zip(each) { *a = (*a).min(b) } }
    }
    let sum: u64 = best.iter().sum();
    best.sort();
    println!("TIME {name}: {} found, mean {} us, median {} us, 95th {} us, most {} us", out.iter().flatten().count(),
        sum / best.len() as u64, best[best.len() / 2], best[best.len() * 95 / 100], best[best.len() - 1]);
    out
}
#[test]
fn trial_cost_plain() { let mut x = trial(); run("routes, no lock", &mut x); run("routes, no lock, again", &mut x); let _ = (&x.w, &x.doors); }
T
python3 - <<'P'
p='v2/crates/worldd/src/decks/tests.rs'; s=open(p).read()
a="    fn new() -> W {\n        let im = import_eden::load(&facts()).expect(\"the world loads\");"
assert a in s
s=s.replace(a,"    fn new() -> W {\n        W::on(&facts())\n    }\n\n    fn on(text: &str) -> W {\n        let im = import_eden::load(text).expect(\"the world loads\");")
open(p,'w').write(s)
P
}
one
cat >> v2/crates/worldd/src/decks/tests/borders.rs <<'T'

#[test]
fn trial_cost_locked() {
    use sim::links::locks::{Lock, Locks};
    let mut x = trial();
    let plain = run("no lock", &mut x);
    let all: Vec<Id> = x.ways.iter().map(|w| w.0.id).collect();
    let table = |doors: &[Id], keys: &[Id]| {
        let lock = Lock { keys: keys.iter().copied().collect(), says: None };
        Arc::new(Locks(doors.iter().map(|d| (*d, lock.clone())).collect()))
    };
    x.t.locks = table(&x.doors, &all);
    assert_eq!(plain, run("every door locked, all have keys", &mut x));
    for n in [1usize, 50, x.doors.len()] {
        let some: Vec<Id> = x.doors.iter().copied().step_by(x.doors.len() / n).collect();
        x.t.locks = table(&some, &[]);
        let (b, node, p) = x.ways[0];
        let t = std::time::Instant::now();
        let _ = x.t.plan(&b, node, p);
        println!("TIME {} locked, no keys: the first way {:?}", some.len(), t.elapsed());
        run("  then, no keys", &mut x);
    }
    // What the clock pays: one look at one door, after the locks changed and without a change.
    let mut looks: Vec<(u128, u128)> = Vec::new();
    let on = |b: &sim::mover::Body| x.t.buildings.iter().flat_map(|b| &b.links)
        .find(|l| l.door.is_some() && l.ends.iter().flatten().any(|e| e.floor == sim::walk::node_of(b))).and_then(|l| l.door);
    let (b, door) = x.ways.iter().find_map(|w| Some((w.0, on(&w.0)?))).expect("a body by a door");
    let mut some: Vec<Id> = x.doors.iter().copied().filter(|d| *d != door).collect();
    some.insert(0, door);
    for _ in 0..40 {
        some.pop();
        x.t.locks = table(&some, &[]);
        let t = std::time::Instant::now();
        let _ = x.t.may_pass(&b, door);
        let first = t.elapsed().as_micros();
        let t = std::time::Instant::now();
        let _ = x.t.may_pass(&b, door);
        looks.push((first, t.elapsed().as_micros()));
    }
    looks.sort();
    println!("TIME a look at a locked door after the locks changed: median {} us, most {} us; again without a change: {} us", looks[20].0, looks[39].0, looks[20].1);
    // The world's own reading, all doors at once, as at a start.
    let mut kinds = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(std::env::var("KINDS").unwrap())];
    while let Some(d) = dirs.pop() {
        for f in std::fs::read_dir(d).unwrap() {
            let f = f.unwrap().path();
            if f.is_dir() { dirs.push(f); continue; }
            if f.extension().is_none_or(|e| e != "json") { continue; }
            if let Ok(j) = parse(&std::fs::read_to_string(&f).unwrap())
                && let Some(k) = j.get("kind").and_then(Json::str).map(str::to_owned) { kinds.push((k, j)); }
        }
    }
    let kinds = Json::Obj(kinds);
    let mut l = crate::locks::Locking::default();
    l.doors(x.doors.iter());
    let tree = x.w.live.tree();
    let t = std::time::Instant::now();
    let n = l.now(tree, &kinds).0.len();
    println!("TIME every door read: {:?}, {n} locked", t.elapsed());
    let t = std::time::Instant::now();
    for _ in 0..1000 { l.now(tree, &kinds); }
    println!("TIME a tick with nothing changed: {:?}", t.elapsed() / 1000);
}
T
(cd $RUNNER_TEMP/base; one)
for d in $RUNNER_TEMP/base $R; do cd $d/v2; echo "TIME in $([ $d = $R ] && echo NEW || echo BASE)"; CARGO_TARGET_DIR=$RUNNER_TEMP/target cargo test --release --locked -p worldd --lib -- trial_cost --nocapture --test-threads 1 2>&1 | grep -v "Compiling\|Downloaded" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { echo "RED"; exit 1; }; done
echo "result 0"
