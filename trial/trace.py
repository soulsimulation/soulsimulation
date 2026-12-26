# TRIAL, never merged: where each stands while the row waits, and which plan of handing up is taken.
import os,sys
V=os.environ.get('V','')
if V=='plain': sys.exit(0)
def sub(p,a,b,n=1):
    s=open(p).read(); assert s.count(a)==n,(p,a,s.count(a)); open(p,'w').write(s.replace(a,b))
T='v2/crates/worldd/tests/edit_served/member_choice.rs'
sub(T,"            assert!(since < most, \"place {slot} is open; said {:?}\", self.said());\n","            self.trace(since);\n            assert!(since < most.min(Duration::from_secs(420)), \"place {slot} is open; said {:?}\", self.said());\n")
sub(T,"            assert!(since < most, \"said {:?}\", self.said());\n            pass(&self.w, Duration::from_secs(1));\n","            assert!(since < most, \"said {:?}\", self.said());\n            self.trace(since + from);\n            pass(&self.w, Duration::from_secs(1));\n")
sub(T,"        let since = world_since(&row.w, row.from);\n        assert!(\n            since < Duration::from_secs(150),","        let since = world_since(&row.w, row.from);\n        row.trace(since);\n        assert!(\n            since < Duration::from_secs(150),")
sub(T,"impl Row {\n","""impl Row {
    fn trace(&self, since: Duration) {
        if since.as_secs() % 2 == 1 { return; }
        let (copy, _) = served_copy(&self.w);
        let mut line = format!("TR {:.1}", since.as_secs_f32());
        for s in &self.w.souls {
            let id = body_of(&self.w, *s);
            let (node, p) = super::deck::body_on(&self.w, id);
            let up = if node == self.w.ground { "g" } else { "UP" };
            let (x, z) = (testworld::SITE_X * 1_000, testworld::YARD_Z * 1_000);
            line += &match node == self.w.ground {
                true => format!(" {}:{up}({},{},{})", id.counter(), (p.x - x) / 1_000, p.y / 1_000, (p.z - z) / 1_000),
                false => format!(" {}:{up}{}({},{},{})", id.counter(), node.counter(), p.x / 1_000, p.y / 1_000, p.z / 1_000),
            };
        }
        for b in &self.beams {
            let t = copy.tree();
            if let Some(n) = t.handle(*b).and_then(|h| t.node(h)) {
                let on = n.parent().map(|p| p.counter());
                line += &format!(" b{}:{on:?}/{:?}", b.counter(), n.slot());
                if let Some(p) = n.place() { line += &format!("({},{},{})", p.position.x / 1_000, p.position.y / 1_000, p.position.z / 1_000); }
            }
        }
        if let Some(s) = self.said().last() { line += &format!(" | {}", s.chars().take(160).collect::<String>()); }
        println!("{line}");
    }

""")
S='v2/crates/worldd/src/steps.rs'
s=open(S).read()
a="                            self.hand_ups.insert(activity, planned);\n                        }\n                        _ => {\n                            self.hand_ups.remove(&activity);\n                        }\n                    }\n                    // #9142: the part a crew is to lift"
assert s.count(a)==1, s.count(a)
s=s.replace(a,"                            rd_say(format!(\"RD PLAN {:?} who {:?} places {:?}\", job, free.iter().take(places.len()).map(|m| m.body.counter()).collect::<Vec<_>>(), places.iter().map(|p| (p.0.counter(), p.1.x / 1_000, p.1.y / 1_000, p.1.z / 1_000)).collect::<Vec<_>>()));\n"+a)
s+='''
fn rd_say(said: String) {
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let mut last = LAST.lock().unwrap();
    if *last != said {
        eprintln!("{said}");
        *last = said;
    }
}
'''
if V=='ladder':
    assert s.count("climbs: c.carried(m.body),")==1; s=s.replace("climbs: c.carried(m.body),","climbs: false,")
open(S,'w').write(s)
if V=='fixed':
    sub('v2/crates/worldd/src/engine/hand_up.rs',"            goes.ground,\n            goes.plan,\n            goes.part,\n","            goes.ground,\n            goes.plan,\n            if tree.node(tree.handle(goes.part)?)?.slot().is_some() { goes.part } else { goes.plan },\n")
if V=='part':
    # As the plan of before, but for the part itself: the build's own things count once.
    sub('v2/crates/worldd/src/engine/hand_up.rs',"            goes.ground,\n            goes.plan,\n            goes.part,\n","            goes.ground,\n            goes.plan,\n            goes.part,\n")
