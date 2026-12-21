import sys,os
p=sys.argv[1]+'/v2/crates/sim/tests/turns.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r('''        r.ticks += 1;
        let now = r.c.now;
''','''        r.ticks += 1;
        let now = r.c.now;
        // Since when each stands within 300 mm of where it does.
        for b in r.c.controller.bodies() {
            let p = b.pose.position;
            let e = still.entry(b.id).or_insert((p, now));
            if dist(e.0, p) > 300_000 { *e = (p, now); }
        }
''')
r('''    r.arrived =
        r.c.controller
''','''    if std::env::var("KNOT").is_ok_and(|v| v.split(',').any(|x| x == seed.to_string())) {
        let (top, foot) = (l.line[l.line.len() - 1], l.line[0]);
        let last = r.state().timeline.iter().rev().take(4).map(|e| format!("{e:?}")).collect::<Vec<_>>();
        println!("KNOT seed {seed} at {} s; granted {:?}; the last turns, newest first:", r.c.now / 1_000_000, r.state().granted.map(|g| g.counter()));
        for e in last { println!("  T {}", e.chars().take(260).collect::<String>()); }
        println!("  top {} {} foot {} {}", top.x/1000, top.z/1000, foot.x/1000, foot.z/1000);
        for b in r.c.controller.bodies() {
            let p = b.pose.position;
            let end = if (p.y - top.y).abs() < LEVEL { top } else { foot };
            let done = arrived(&r.c, b.id).map(|a| a / 1_000_000);
            if done.is_some() && dist(p, end) > 2_500_000 { continue; }
            println!("  B {} {} ({}, {}) to end {} {} still since {} s nearest {:?}", b.id.counter(), if end.y == top.y { "up" } else { "down" }, p.x/1000, p.z/1000, dist(p, end)/1000,
                match done { Some(d) => format!("ARRIVED {d} s"), None => format!("walking waits={}", waiting(r.c.fields.get(&b.id)).is_some()) }, still[&b.id].1 / 1_000_000,
                { let mut n: Vec<(i64, u64, bool)> = r.c.controller.bodies().filter(|o| o.id != b.id && (o.pose.position.y - p.y).abs() < LEVEL).map(|o| (dist(o.pose.position, p) / 1000, o.id.counter(), arrived(&r.c, o.id).is_some())).filter(|n| n.0 < 650).collect(); n.sort(); n });
        }
    }
    r.arrived =
        r.c.controller
''')
r('''    let mut slow_since: BTreeMap<Id, i64> = BTreeMap::new();
''','''    let mut slow_since: BTreeMap<Id, i64> = BTreeMap::new();
    let mut still: BTreeMap<Id, (Vec3, i64)> = BTreeMap::new();
''')
t=p+'.tmp'; open(t,'w').write(s); os.replace(t,p)
