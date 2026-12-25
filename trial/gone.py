import os,re
p='v2/crates/worldd/tests/edit_served/member_sheets.rs'; s=open(p).read()
s+="""
#[test]
fn trial_gone_at() {
    let at: Vec<i64> = std::env::var("AT").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    let (y, x, k) = (at[0] * 1_000, (testworld::SITE_X + at[1]) * 1_000, at[2] as usize);
    one_gone(&format!("trial-gone-{}-{}-{}", at[0], at[1] + 20_000, at[2]), k, |p| p.y >= y && p.x >= x);
}
#[test]
fn trial_bodies() {
    let v = std::env::var("BODIES").unwrap();
    let b: Vec<&str> = v.split(',').collect();
    let b: [&str; 5] = b.try_into().unwrap();
    let b: [&'static str; 5] = b.map(|x| &*x.to_owned().leak());
    again_as(&format!("trial-{}", v.replace(',', "-")), Some(b), false);
}
"""
s=s.replace("bodies: Option<[&str; 5]>, slope: bool)","bodies: Option<[&'static str; 5]>, slope: bool)")
s=s.replace("""                self.told().join("\\n")
            );
            pass(""","""                {
                    use replica::rules::json::Value as _J;
                    let t = copy.tree();
                    let mut out = self.told();
                    let mut todo = vec![t.root()];
                    while let Some(h) = todo.pop() {
                        todo.extend(t.children(h).unwrap_or(&[]).iter().copied());
                        let Some(n) = t.node(h) else { continue };
                        if !n.kind().as_str().contains("activity") { continue }
                        let ms: Vec<String> = t.links_of(h).unwrap_or(&[]).iter().filter(|e| t.ty(e).as_str() == replica::activity::MEMBER).map(|e| format!("{}", show(e.other))).collect();
                        let g = n.fields().get(&grips::F_GRIPS).and_then(Holds::read);
                        out.push(format!("CREW {} {} in {:?} members {ms:?} grips {:?}", show(n.id()), n.kind().as_str(), n.parent().map(show), g.map(|g| (g.phase, show(g.load), g.holds.iter().map(|h| show(h.body)).collect::<Vec<_>>()))));
                        for (k, v) in n.fields() { if *k != grips::F_GRIPS { out.push(format!("   field {k}: {}", format!("{v:?}").chars().take(300).collect::<String>())); } }
                    }
                    for (k, b) in self.row.bodies.iter().enumerate() {
                        if t.handle(*b).is_some() { out.push(format!("Soul {k} {} at {:?}", show(*b), super::deck::body_on(&self.row.w, *b))); }
                    }
                    out.push(format!("part at {:?}", self.row.lies(self.sheets[0])));
                    out.join("\\n")
                }
            );
            pass(""")
assert "CREW {}" in s
s=s.replace("Duration::from_secs(1_200));\n    println!(\"told","Duration::from_secs(300));\n    println!(\"told",1)
open(p,'w').write(s)
if os.environ["ARM"].startswith("old"):
    p='v2/crates/worldd/src/engine.rs'; s=open(p).read()
    a="taken_up::leaves_hands(why)"; assert s.count(a)==1
    open(p,'w').write(s.replace(a,"(why == RESTARTED)"))
