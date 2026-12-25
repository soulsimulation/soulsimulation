p='v2/crates/worldd/tests/edit_served/leave_braces.rs'; s=open(p).read()
a="    let told = up.told(one.crew, since);\n    assert!(!told.iter().any(|n| n == BRACING), \"{told:?}\");\n    assert_eq!(up.stock_of(one.place), None);"
assert s.count(a)==1
s=s.replace(a,a+"""
    let out = logged_all(&up.b.w).len();
    for k in 0..12 {
        pass(&up.b.w, Duration::from_secs(10));
        let live = served_copy(&up.b.w).0;
        let t = live.tree();
        let held: Vec<_> = holds(t).into_iter().map(|(c, h)| (show(c), show(h.load), h.phase.clone(), h.holds.len())).collect();
        println!("AFTER {} {}s: place {:?} held {held:?} told {:?}", one.place, 10 * (k + 1), up.stock_of(one.place).map(show), up.told(up.b.parent, out));
    }""")
open(p,'w').write(s)
