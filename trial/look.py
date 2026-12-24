p='v2/crates/worldd/src/assembly.rs'; s=open(p).read()
a="            if moved || refilled || joined || due {\n                eprintln!(\n"
assert s.count(a)==1
s=s.replace(a,"""            if moved || refilled || joined || due {
                eprintln!("LOOK opened {slot}: thing {:?} stood {:?} now {:?} about {about} refilled {refilled} joined {joined} due {due}",
                    s.thing.map(|(t, was)| (show(t), rested(tree, t) != was)), s.stood.map(|(b, p)| (show(b), p)), s.stood.and_then(|(b, _)| body_at(b)));
                eprintln!(
""")
open(p,'w').write(s)
p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
a="        let about = self.about_way(tree, &b.runner.controller, crew, (m.body, place.0), now)?;\n"
assert s.count(a)==1
s=s.replace(a,a+"""        {
            let c = &b.runner.controller;
            let who = |ms: &[Member]| ms.iter().map(|m| show(m.body)).collect::<Vec<_>>();
            eprintln!("LOOK over {}: crew {:?} everyone {:?} stood {stood:?}", place.1, self.activities.members(crew).map(who), self.activities.everyone(parent).map(who));
            for m in self.activities.everyone(parent).unwrap_or_default() {
                let on = self.activities.holder(m.body);
                let h = on.and_then(|a| holds_on(tree, a)).filter(|h| h.of(m.body).is_some());
                eprintln!("LOOK {} at {:?} in {:?} holds {:?}", show(m.body), c.body(m.body).map(|b| b.pose.position), on.map(show), h.map(|h| (show(h.load), h.phase)));
            }
        }
""")
open(p,'w').write(s)
