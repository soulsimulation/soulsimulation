# Trial only: what the rule finds in the public map, and what changes with it.
p='crates/sim/src/ground/stands.rs'; s=open(p).read(); a='    let n = tree.node(h)?;\n    let laid = '
assert s.count(a)==1
s=s.replace(a,'    if OFF.load(std::sync::atomic::Ordering::Relaxed) { return None; }\n'+a)+'\n/// Trial.\npub static OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\n'
open(p,'w').write(s)
p='crates/worldd/src/edit_places/ground_tests.rs'; s=open(p).read()
i=s.index('fn eden_judging_cost_a_tick() {'); j=s.index('    let standard = replica::kinds::sizes::Size::Standard;',i)
body=s[i:j].replace('eden_judging_cost_a_tick','trial_eden_on_decks').replace('use std::time::{Duration, Instant};','use std::time::Instant;').replace('    use crate::places::ground_at;\n','').replace('    let ids: BTreeMap<String, Id> = im.nodes.iter().map(|(n, i)| (n.clone(), *i)).collect();\n','')
body+='''    town.set_entry(Vec3::ZERO);
    let g = town.tree.handle(town.ground).unwrap();
    let kids: Vec<Id> = town.tree.children(g).unwrap().iter().map(|h| town.tree.node(*h).unwrap().id()).collect();
    let name = |town: &Town, id: Id| { let n = town.tree.node(town.tree.handle(id).unwrap()).unwrap(); import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned() };
    let t = Instant::now();
    let on: Vec<(Id, Id)> = kids.iter().filter_map(|k| Some((*k, sim::ground::stands::deck_under(&town.tree, town.ground, *k)?.floor))).collect();
    println!("EDEN {} things of the ground, {} on a deck, asked in {:?}", kids.len(), on.len(), t.elapsed());
    let t = Instant::now();
    let asked = { let view = town.view(); kids.iter().filter(|k| view.deck_under(view.tree, **k).is_some()).count() };
    println!("EDEN as a town asks: {asked} on a deck, in {:?}", t.elapsed());
    let mut by: BTreeMap<(String, String, bool), usize> = BTreeMap::new();
    for (k, f) in &on {
        let of = town.tree.node(town.tree.handle(*f).unwrap()).unwrap().parent().unwrap();
        let solid = town.tree.node(town.tree.handle(*k).unwrap()).unwrap().fields().contains_key(&sim::ground::scene::F_SOLIDS);
        *by.entry((name(&town, *k), name(&town, of), solid)).or_default() += 1;
    }
    for ((k, of, solid), n) in by { println!("EDEN on: {n} {k} on {of}{}", if solid { ", solid" } else { "" }); }
    let mut told = Vec::new();
    for off in [true, false] {
        sim::ground::stands::OFF.store(off, std::sync::atomic::Ordering::Relaxed);
        let t = Instant::now();
        let r = crate::no_reach::NoReach::of(&mut town, &kinds);
        let took = t.elapsed();
        let t = Instant::now();
        let places: BTreeMap<(Id, u64), (Id, i64, i64)> = crate::places::register(&mut town, &kinds).0.into_iter().map(|p| ((p.thing, p.place.slot), (p.floor, p.place.stand[0], p.place.stand[1]))).collect();
        println!("EDEN {}: unreachable {:?} in {took:?}, {} places read in {:?}", if off { "before" } else { "after" }, r.counts(), places.len(), t.elapsed());
        told.push((r, places));
    }
    let floors: Vec<Id> = town.buildings.iter().flat_map(|b| b.floors.keys().copied()).collect();
    for off in [true, false, true, false] {
        sim::ground::stands::OFF.store(off, std::sync::atomic::Ordering::Relaxed);
        let t = Instant::now();
        let solids: usize = floors.iter().filter_map(|f| sim::ground::scene::Scene::of(&town.tree, *f).ok()).map(|s| s.solids.len()).sum();
        println!("EDEN {}: {} floors read in {:?}, {solids} boxes", if off { "before" } else { "after" }, floors.len(), t.elapsed());
    }
    let (b, a) = (&told[0], &told[1]);
    for (k, v) in &a.1 { if b.1.get(k) != Some(v) { println!("EDEN place of {} {k:?}: {:?} -> {v:?}", name(&town, k.0), b.1.get(k)); } }
    let lines = |r: &crate::no_reach::NoReach| -> BTreeSet<String> { format!("{r:?}").split("}, (").map(str::to_owned).collect() };
    let (x, y) = (lines(&b.0), lines(&a.0));
    for l in x.difference(&y) { println!("EDEN now reached: {}", &l[..l.len().min(160)]); }
    for l in y.difference(&x) { println!("EDEN now NOT: {}", &l[..l.len().min(160)]); }
}

'''
k=s.rindex('/// ',0,i); at=s.rindex('\n}\n',0,i)+3
s=s[:at]+'\n#[test]\n#[ignore]\n#[allow(clippy::disallowed_methods)]\n'+body+s[at:]
open(p,'w').write(s)
