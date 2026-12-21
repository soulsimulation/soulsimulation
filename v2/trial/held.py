import sys,os
p=sys.argv[1]+'/v2/crates/sim/tests/turns.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r('''        // Since when each stands within 300 mm of where it does.
''','''        for b in r.c.controller.bodies() {
            if r.c.controller.held(b.id) { *held.entry(b.id).or_insert(0u32) += 1; }
        }
        // Since when each stands within 300 mm of where it does.
''')
r('''    let mut still: BTreeMap<Id, (Vec3, i64)> = BTreeMap::new();
''','''    let mut still: BTreeMap<Id, (Vec3, i64)> = BTreeMap::new();
    let mut held: BTreeMap<Id, u32> = BTreeMap::new();
''')
r('''    if std::env::var("KNOT")''','''    let short = r.c.controller.bodies().filter(|b| arrived(&r.c, b.id).is_some() && b.pose.position.z.abs() < 1_500_000).count();
    println!("HELD seed {seed}: {} crossers held on the stair, {} ticks in all; {short} arrived and stand off every goal, by the stair's ends; left over {}", held.len(), held.values().sum::<u32>(), r.c.controller.bodies().filter(|b| !r.c.staying.contains(&b.id) && arrived(&r.c, b.id).is_none()).count());
    if std::env::var("KNOT")''')
t=p+'.tmp'; open(t,'w').write(s); os.replace(t,p)
