import os
p='v2/crates/worldd/tests/edit_served/member_storeys.rs'; s=open(p).read()
a="    let stopped = loop {"
assert s.count(a)==1
i=s.index(a); j=s.index("\n    };\n",i)+len("\n    };\n")
s=s[:j]+"""
    {
        let mut was: BTreeMap<Id, (u64, Vec3, Id)> = BTreeMap::new();
        let mut rows_out: BTreeMap<Id, Vec<String>> = BTreeMap::new();
        served_copy_by(&w, &mut |copy, p| {
            let t = copy.tree();
            let Some(ground) = t.handle(w.ground) else { return };
            let (Some(Value::Uint(tick)), Some(Value::Array(rows))) = (p.rest.get(&answers::TICK), p.rest.get(&answers::BODIES)) else { return };
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                let Some(x) = t.handle(pose.frame.node).and_then(|h| sim::ground::scene::xform_to(t, h, ground).ok()) else { continue };
                let f = x.point(pose.position).unwrap();
                if let Some((then, g, _)) = was.insert(b, (*tick, f, pose.frame.node)) {
                    let d = f.minus(g).unwrap();
                    let step = (d.x.pow(2) + d.y.pow(2) + d.z.pow(2)).isqrt() / 1000;
                    if (8430..=8475).contains(tick) { rows_out.entry(b).or_default().push(format!("{tick}(+{}):{step}", tick - then)); }
                }
            }
            for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                if let Some(Value::Uint(tick)) = p.rest.get(&answers::TICK) && (8430..=8475).contains(tick) { println!("EV {tick} {} {}", ev.name.as_str(), format!("{:?}", ev.fields).chars().take(300).collect::<String>()); }
            }
        });
        for (b, r) in rows_out { println!("WALK {} {}", show(b), r.join(" ")); }
    }
"""+s[j:]
open(p,'w').write(s)
if os.environ["ARM"].endswith("-off"):
    p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
    a="""                        b.looks_on
                            .extend(members.iter().map(|m| (activity, m.body)));
"""
    assert s.count(a)==1
    s=s.replace(a,"")
    open(p,'w').write(s)
