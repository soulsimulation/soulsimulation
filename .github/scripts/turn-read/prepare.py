"""Trial only. Insert read-only numbers into the single clocked fixture."""
from pathlib import Path

root = Path('v2/crates')
src = root / 'worldd/src'
test = root / 'worldd/tests/edit_served/deck_kinds.rs'
test.write_text(test.read_text() + Path(__file__).with_name('loose.rs').read_text())

def before(path, anchor, text):
    data = path.read_text()
    assert data.count(anchor) == 1
    path.write_text(data.replace(anchor, text + '\n' + anchor))

before(src/'answers.rs', '                    self.carry_waits.remove(&(a, walker));', '''
                    eprintln!("PROOF grant {:?}", [now,a.counter() as i64,k.front.counter() as i64,
                        walker.counter() as i64,walk.counter() as i64,id.counter() as i64,
                        going as i64,finish as i64,turn.is_some() as i64,at[0],at[1],ends[0],ends[1]]);
''')
before(src/'answers.rs', '        // #6300: a crew\'s bodies and the load they carry take each tick', '''
        for (&(a, walker), (order, led, turned, _, _)) in &self.carry_follows {
            let open = b.orders.open(walker).is_some_and(|o|
                o.intent == *order && o.source.target == Some(Target::Node(led.front)));
            eprintln!("PROOF active {:?}", [now, a.counter() as i64,
                led.walk.counter() as i64,order.counter() as i64,*turned as i64,
                (b.moving(led.front) == Some(led.walk)) as i64, open as i64]);
        }
''')
before(root/'skills/src/close/mod.rs','        let offset = self.offset_now(them, offset, now);', '''
        eprintln!("PROOF basis {:?}", [now,me.x,me.z,them.x,them.z,offset[0],offset[1],pace]);
''')
before(root/'skills/src/close/mod.rs','        self.asked = Some((gap, now, speed));\n        go(host, along(place.x - me.x, place.z - me.z, speed));', '''
        eprintln!("PROOF steer {:?}", [now, place.x, place.z, offset[0],offset[1],gap,pace,speed]);
''')
before(src/'engine.rs','        if let Err(by) = carry_room::met(\n            self.live,', '''
        if let Some(Ok(poses)) = &sample {
            for id in ends {
                if let (Some(pair),Some(build)) = (path(id),controller.build(id)) {
                    for i in 0..2 {
                        let m = pair[i];
                        let p = m.pose.position;
                        let h = sim::activity::carry::clear::Stands {
                            body:id, feet:p, radius:build.size.radius_mm()*1000, height:build.height_mm*1000,
                        };
                        let d = sim::activity::carry::clear::depth(&carry.load, poses[i], &h).unwrap_or(-1);
                        let (s,u) = match m.pose.support {
                            replica::pose::Support::Surface {surface,height} => (surface.counter() as i64,height),
                            _ => (-1,-1)
                        };
                        eprintln!("PROOF path {:?}", [at,key.counter() as i64,id.counter() as i64,i as i64,
                            p.x,p.y,p.z,m.linear.x,m.linear.z,h.radius,h.height,s,u,
                            (m.pose.frame.node == carry.ground) as i64,d]);
                    }
                }
            }
        }
''')
before(src/'engine.rs', '                self.loads.insert(key, (carry.ground, sweep));\n                true', '''
                eprintln!("PROOF accepted {:?}",[at,key.counter() as i64,f.x,f.z,k.x,k.z]);
''')
