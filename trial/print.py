p = "crates/worldd/src/engine/no_progress.rs"
s = open(p).read()
a = "        let kept = &self.no_progress[&activity];\n"
assert s.count(a) == 1
s = s.replace(a, a + '''        if now % 10_000_000 < 50_000 {
            let at = |id: Id| c.body(id).map(|m| (show(m.pose.frame.node), m.pose.position.x / 1000, m.pose.position.z / 1000));
            eprintln!("STALLED {} crew {:?} part {:?} at work {:?} clear {:?} free {:?} asked {:?}", now / 1_000_000, crew.map(|a| show(a)), part.map(|a| show(a)), kept.at_work.iter().map(|i| (show(*i), at(*i))).collect::<Vec<_>>(), self.step_clears.iter().map(|(i, s)| (show(*i), s.down, s.to.0)).collect::<Vec<_>>(), free.iter().map(|m| (show(m.body), at(m.body))).collect::<Vec<_>>(), kept.asked.keys().map(|i| show(*i)).collect::<Vec<_>>());
        }
''')
b = "        let sent = !steps.is_empty();\n"
assert s.count(b) == 1
s = s.replace(b, b + '''        eprintln!("SENT {} {:?}", now / 1_000_000, steps.iter().map(|(i, s)| (show(*i), s.down, s.to.0)).collect::<Vec<_>>());
''')
open(p, "w").write(s)
