p='crates/sim/src/ground/open.rs'; s=open(p).read()
a="        let mut reread = Vec::new();\n        for k in near {"; assert s.count(a)==1
s=s.replace(a,"        let t0 = std::time::Instant::now();\n        let all = near.len();\n        let see = near.iter().filter(|k| parts[k].may_see(&beside.fills)).count();\n        let by = near.iter().filter(|k| parts[k].bb.is_some_and(|b| changed_bbs.iter().any(|c| meets(&grow(b, reach), c)))).count();\n"+a)
b="        // The ground's doorways are placed by the buildings they lead into (`Scene::ground_doorways`): read again, and"; assert s.count(b)==1
s=s.replace(b,"        eprintln!(\"COUNT radius {radius}: near {all}, may see {see}, by bounds {by}, reread {}, read in {:?}\", reread.len(), t0.elapsed());\n"+b); open(p,'w').write(s)
