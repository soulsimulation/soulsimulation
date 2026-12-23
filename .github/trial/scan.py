# TRIAL: times how long each thread of one edit asks every child of the ground how far it reaches (near_of, no Among).
def sub(p,a,b):
    s=open(p).read(); assert s.count(a)==1,(p,a,s.count(a)); open(p,'w').write(s.replace(a,b))
S='crates/sim/src/ground/scene.rs'; T='crates/sim/src/walk/town.rs'
sub(S,"""            let kids = tree.children(ground).ok_or("a node that is gone")?.iter();
            kids.copied()
                .filter(|&c| meets(may_fill(tree, ground, c), bb))
                .collect()
""","""            let t0 = std::time::Instant::now();
            let kids = tree.children(ground).ok_or("a node that is gone")?.iter();
            let v: Vec<Handle> = kids
                .copied()
                .filter(|&c| meets(may_fill(tree, ground, c), bb))
                .collect();
            let mut scans = SCANS.lock().unwrap();
            let e = scans.entry(format!("{:?}", std::thread::current().id())).or_default();
            e.0 += 1;
            e.1 += t0.elapsed().as_secs_f64() * 1e3;
            v
""")
sub(S,"pub(crate) type Among<'a>","pub(crate) type Among<'a>") 
s=open(S).read(); s+="\npub(crate) static SCANS: std::sync::Mutex<std::collections::BTreeMap<String, (u32, f64)>> =\n    std::sync::Mutex::new(std::collections::BTreeMap::new());\n"; open(S,'w').write(s)
sub(T,"        let prerequisites = Arc::new(Self::prerequisites(base, part));\n        let words","        crate::ground::scene::SCANS.lock().unwrap().clear();\n        let t0 = std::time::Instant::now();\n        let prerequisites = Arc::new(Self::prerequisites(base, part));\n        let words")
sub(T,"        Ok(Rebuilt {\n            prerequisites,\n            words,\n","        {\n            let scans = crate::ground::scene::SCANS.lock().unwrap();\n            let most = scans.values().map(|s| s.1).fold(0.0, f64::max);\n            let n: u32 = scans.values().map(|s| s.0).sum();\n            println!(\"SCAN threads {}, scans {n}, slowest thread {most:.1} ms, all {:.1} ms, of edit {:.1} ms\", scans.len(), scans.values().map(|s| s.1).sum::<f64>(), t0.elapsed().as_secs_f64() * 1e3);\n        }\n        Ok(Rebuilt {\n            prerequisites,\n            words,\n")
