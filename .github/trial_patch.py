# patch_run.py <variant>: run in v2/ of a checkout, never committed. The crowd gate prints every event of some bodies between two ticks; and the variant's change.
import sys
p = 'crates/worldd/tests/acts/crowd_gate.rs'; s = open(p).read()
a = '''    // `CROWD_GATE_TRACE=rest` prints each pair at rest too near'''
assert s.count(a) == 1
s = s.replace(a, '''    if let Ok(v) = std::env::var("CROWD_GATE_EVENTS") {
        let mut v = v.split(':');
        let who: Vec<usize> = v.next().unwrap().split(',').map(|k| k.parse().unwrap()).collect();
        let (from, to): (i64, i64) = (v.next().unwrap().parse().unwrap(), v.next().unwrap().parse().unwrap());
        for o in orders.iter().filter(|o| who.contains(&o.body)) {
            println!("ev order b{} {:?} to {} seat {:?} sent {} expected {:?} answered {:?}", o.body, o.verb, o.place, o.seat, o.sent, o.expected_us, o.answered);
        }
        let name = |id: Id| (0..s.at.len()).find(|k| body_id(*k) == id).map_or(format!("{id:?}"), |k| format!("b{k}"));
        let log = s.run.store.0.lock().unwrap().bytes.clone();
        for rec in recover(&log).unwrap().records {
            if sim::recorder::is_input(&rec) { continue; }
            for e in Part::read(&rec).unwrap().effects {
                let t = e.envelope.at / TICK_US;
                if t < from || t > to { continue; }
                for v in e.events.iter().flatten() {
                    let ids: Vec<Id> = v.fields.values().filter_map(|x| replica::effects::read_id(x).ok()).chain([e.envelope.node]).collect();
                    if !ids.iter().any(|id| who.iter().any(|k| body_id(*k) == *id)) { continue; }
                    let f: Vec<String> = v.fields.iter().map(|(k, x)| match replica::effects::read_id(x) {
                        Ok(id) => format!("{k}={}", name(id)),
                        _ => format!("{k}={}", format!("{x:?}").chars().take(110).collect::<String>()),
                    }).collect();
                    println!("ev {t} {} on {}: {}", v.name.as_str(), name(e.envelope.node), f.join(" "));
                }
            }
        }
        for k in &who {
            let mut last = 0;
            for r in tr[*k].iter().filter(|r| r.tick >= from && r.tick <= to) {
                if r.tick - last < 10 { continue; }
                last = r.tick;
                println!("ev row {} b{k} at ({}, {}, {}) seated {}", r.tick, r.at.x / 1000, r.at.y / 1000, r.at.z / 1000, r.seated);
            }
        }
    }
''' + a)
open(p, 'w').write(s)
v = sys.argv[1]
p = 'crates/sim/src/unstick/mod.rs'; s = open(p).read()
G = '''        // Its own walk is over and it does not go back: the place it was granted for that is free for others.
        if walker != body && !runner.running(body) {
            runner.end_order(body);
        }
'''
if v == 'a':
    assert s.count(G) == 1
    s = s.replace(G, '')
    b = '''        let (_, from, to) = self.led_along(runner, by, body, vec![to])?;
'''
    assert s.count(b) == 1
    s = s.replace(b, b + '''        if !runner.running(body) {
            runner.end_order(body);
        }
''')
    open(p, 'w').write(s)
