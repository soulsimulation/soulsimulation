p='v2/crates/worldd/tests/edit_served/leave_braces.rs'; s=open(p).read()
a="    let told = up.told(one.crew, since);\n    assert!(!told.iter().any(|n| n == BRACING), \"{told:?}\");\n    assert_eq!(up.stock_of(one.place), None);"
assert s.count(a)==1
s=s.replace(a,a+"""
    let out = logged_all(&up.b.w).len();
    for (n, w) in waits_since(&up.b.w, 0, up.b.parent) {
        println!("BUILD before {n:?}: {} {}", w.name, w.words);
    }
    for k in 0..6 {
        pass(&up.b.w, Duration::from_secs(20));
        let live = served_copy(&up.b.w).0;
        let t = live.tree();
        let held: Vec<_> = holds(t).into_iter().map(|(c, h)| (show(c), show(h.load), h.phase.clone(), h.holds.len())).collect();
        println!("AFTER {}s: held {held:?} members {:?}", 20 * (k + 1), tree_members(&up.b.w, up.b.parent));
    }
    for (n, w) in waits_since(&up.b.w, out, up.b.parent) {
        println!("BUILD after {n:?}: {} {}", w.name, w.words);
    }""")
open(p,'w').write(s)
