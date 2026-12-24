# Measuring only: the whole-build test says every wait and every turn back instead of stopping at the first.
p = 'v2/crates/worldd/tests/edit_served/member_bay.rs'
s = open(p).read()


def sub(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


sub('''                    .unwrap_or_else(|why| panic!("{} us before {remaining} {last} {why}", env.at));
''', '''                    .unwrap_or(false);
''')
sub('''                                panic!(
                                    "{} us before {remaining} {last} {pending} {} goals={children:?} seated={placed:?}",
                                    env.at,
                                    text(3)
                                )
''', '''                                eprintln!("PROBE {:.2} WAIT {pending} {} | {last}", env.at as f64 / 1e6, text(3));
                                eprintln!("PROBE   at {}", probe_stand(t, &ms, (x, z)));
''')
sub('''                                    panic!("{} us {last} reversed, {placed:?}", env.at)
''', '''                                    eprintln!("PROBE {:.2} TURNED BACK {last}", env.at as f64 / 1e6);
                                    eprintln!("PROBE   at {}", probe_stand(t, &ms, (x, z)));
''')
sub('''                            if let Some(goal) = assigned.insert(id, *slot) {
                                assert_eq!(goal, *slot);
                                assert_eq!(phases[&id], ["souls:lift", "souls:set-down"]);
                            }
''', '''                            assigned.insert(id, *slot);
''')
sub('''                            last = format!("take {} {id:?}", slots[*slot as usize - 1].0);
''', '''                            last = format!("take {} {id:?}", slots[*slot as usize - 1].0);
                            let crew = replica::activity::Node::from_fields(fields).unwrap();
                            let who: Vec<_> = crew.members.iter().map(|m| m.body.counter()).collect();
                            eprintln!("PROBE {:.2} {last} by {who:?} | {}", env.at as f64 / 1e6, probe_stand(t, &ms, (x, z)));
''')
sub('''                            last = format!("{:?} {:?} by {:?}", f[&3], f[&4], m.body);
''', '''                            last = format!("{:?} {:?} by {:?}", f[&3], f[&4], m.body);
                            eprintln!("PROBE {:.2} step {last}", env.at as f64 / 1e6);
''')
sub('''                            last = format!("{} {id:?} {phase}", slots[slot as usize - 1].0);
''', '''                            last = format!("{} {id:?} {phase}", slots[slot as usize - 1].0);
                            eprintln!("PROBE {:.2} {last} | {}", env.at as f64 / 1e6, probe_stand(t, &ms, (x, z)));
''')
sub('''                    eprintln!("{} {label} {id:?} {last}", part.effects[0].envelope.at);
''', '''                    eprintln!("PROBE {:.2} IN {label}, {} of {n}", part.effects[0].envelope.at as f64 / 1e6, placed.len());
''')
sub('''        assert!(
            world_since(&w, progress) < Duration::from_secs(90),
''', '''        probe_n += 1;
        if world_since(&w, progress) > Duration::from_secs(20) && probe_n % 8 == 0 {
            eprintln!("PROBE still {:?} | {}", world_since(&w, progress), probe_stand(copy.tree(), &ms, (x, z)));
        }
        if world_since(&w, progress) >= Duration::from_secs(130) {
            eprintln!("PROBE STOPPED at {} of {n}, before {remaining}, {last}", placed.len());
        }
        assert!(
            world_since(&w, progress) < Duration::from_secs(130),
''')
sub('''        if placed.len() == n && children.keys().all(|id| copy.tree().handle(*id).is_none()) {
''', '''        if placed.len() == n && children.keys().all(|id| copy.tree().handle(*id).is_none()) {
            eprintln!("PROBE FILLED {n} of {n}");
''')
sub('''    let mut root_starts = 0;
    loop {
''', '''    let mut root_starts = 0;
    let mut probe_n = 0u64;
    loop {
''')
s += '''
/// Where each member's body is, m from the plan, and which slot or thing it is in.
fn probe_stand(t: &replica::tree::Tree, ms: &[replica::activity::Member], (x, z): (i64, i64)) -> String {
    ms.iter()
        .map(|m| {
            let n = t.node(t.handle(m.body).unwrap()).unwrap();
            let p = n.place().unwrap().position;
            let v = n.moved().map_or(0, |m| m.linear.x.abs() + m.linear.z.abs());
            format!("{} ({:.2},{:.2}){}", m.body.counter(), (p.x / 1000 - x) as f64 / 1e3, (p.z / 1000 - z) as f64 / 1e3, if v > 0 { "~" } else { "" })
        })
        .collect::<Vec<_>>()
        .join(" ")
}
'''
open(p, 'w').write(s)
