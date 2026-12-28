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
    let sat: Vec<Id> = kids.iter().copied().filter(|k| { let n = town.tree.node(town.tree.handle(*k).unwrap()).unwrap(); n.fields().contains_key(&sim::ground::scene::F_SOLIDS) }).take(20).collect();
    let g = Some(town.ground);
    let t = Instant::now();
    let a: Vec<_> = sat.iter().map(|s| super::on_floor(&town.tree, g, *s, Vec3::ZERO)).collect();
    println!("EDEN doors before the mend: {} asked for one door in {:?}", sat.len(), t.elapsed());
    let t = Instant::now();
    let b: Vec<_> = { let view = town.view(); sat.iter().map(|s| super::on_floor_with(view.tree, g, (*s, Vec3::ZERO), |k| view.deck_under(view.tree, k))).collect() };
    println!("EDEN doors after it: {} asked for a tick in {:?}, the same answers: {}", sat.len(), t.elapsed(), a == b);
    let t = Instant::now();
    let n = { let view = town.view(); kids.iter().filter(|s| super::on_floor_with(view.tree, g, (**s, Vec3::ZERO), |k| view.deck_under(view.tree, k)).is_some()).count() };
    println!("EDEN doors after it, {n} things at once in {:?}", t.elapsed());
    let t = Instant::now();
    let many = super::Decks::of(&town.tree, g);
    let c: Vec<_> = sat.iter().map(|s| many.on_floor(*s, Vec3::ZERO)).collect();
    println!("EDEN edit, floors read once: {} things in {:?}, the same answers: {}", sat.len(), t.elapsed(), a == c);
    let t = Instant::now();
    let m = kids.iter().filter(|s| many.on_floor(**s, Vec3::ZERO).is_some()).count();
    println!("EDEN edit, {m} more in {:?}", t.elapsed());
}

'''
k=s.rindex('/// ',0,i); at=s.rindex('\n}\n',0,i)+3
s=s[:at]+'\n#[test]\n#[ignore]\n#[allow(clippy::disallowed_methods)]\n'+body+s[at:]
open(p,'w').write(s)
