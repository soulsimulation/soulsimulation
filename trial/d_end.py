# TRIAL: what stays open for two minutes after the last part of a take-down lies, and why its crew does not go.
p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
def r(a,b):
    global s; assert s.count(a)==1,(a[:70],s.count(a)); s=s.replace(a,b)
r('''            // Leave a completed child in place for a direct request addressed to it this tick.
''','''            if member_parent(tree, a) == Some(parent) && now % 2_000_000 < 50_000 {
                eprintln!("ENDS {now} {} goal {} named {} working {} carries {} raising {} kept {} members {} holds {:?} asked {}",
                    show(a), goal_of(tree, a).is_some(), named_load(tree, a).is_some(),
                    self.working(&b.runner.controller, a, now), self.carries.contains_key(&a), self.raising.contains_key(&a),
                    self.kept.contains_key(&a), self.activities.everyone(a).map_or(0, <[_]>::len),
                    holds_on(tree, a).map(|h| h.phase.clone()),
                    self.activities.everyone(a).and_then(|ms| ms.last()).map(|m| self.follower_join(tree, m.body, m.soul) == Some((a, m.intent))).unwrap_or(false));
            }
            // Leave a completed child in place for a direct request addressed to it this tick.
''')
open(p,'w').write(s)
p='v2/crates/worldd/tests/edit_served/storeys_down.rs'; s=open(p).read()
r('''        let handed = self.handed_down();
''','''        let done = world_tick(&self.w);
        println!("AFTER the last part");
        while world_since(&self.w, done) < Duration::from_secs(120) {
            let at = world_tick(&self.w) - from;
            for part in self.read.read_on() {
                self.says(&part, at, &told, &mut feet, &mut why);
            }
            let t = self.read.copy.tree();
            let mut stack = vec![t.root()];
            let mut open = Vec::new();
            while let Some(h) = stack.pop() {
                stack.extend(t.children(h).unwrap_or(&[]).iter().copied());
                let Some(n) = t.node(h) else { continue };
                if n.kind().as_str().contains("_activity") {
                    let m = replica::activity::Node::from_fields(n.fields()).map(|n| n.members.len()).unwrap_or(99);
                    open.push(format!("{} {} members {m}", plain(n.kind().as_str()), show(n.id())));
                }
            }
            println!("tick {at} OPEN {open:?} holds {:?} says {:?}", self.holds(t), super::teardown::says_in(t, self.apart));
            pass(&self.w, Duration::from_secs(5));
        }
        let handed = self.handed_down();
''')
open(p,'w').write(s)
