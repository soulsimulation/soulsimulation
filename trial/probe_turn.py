# Measuring only (#9242): what each crew's next move was refused with, once per change, with the world's time.
p = 'v2/crates/worldd/src/steps.rs'
s = open(p).read()
a = '''                        let next = self.member_part(&tree, b, a, now, &busy, walking);
'''
assert s.count(a) == 1
s = s.replace(a, a + '''                        {
                            static WAS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
                            let said = match &next {
                                Ok(None) => "stands or works".to_string(),
                                Ok(Some(ApproachWalk::Lead(..))) => "lead".to_string(),
                                Ok(Some(ApproachWalk::Leg(..))) => "leg".to_string(),
                                Ok(Some(ApproachWalk::Passage(..))) => "passage".to_string(),
                                Err(r) => format!("{}: {}", r.name, r.detail),
                            };
                            let mut was = WAS.lock().unwrap();
                            if *was != said {
                                eprintln!("PROBE-MOVE {:.2} crew {} {}", now as f64 / 1e6, a.counter(), said);
                                *was = said;
                            }
                        }
''')
a = '''                if turned.is_err() || !self.turning_crew(&b.runner.controller, crew) {
'''
assert s.count(a) == 1
s = s.replace(a, '''                if let Err(r) = &turned {
                    eprintln!("PROBE-TURN {:.2} crew {} {}: {}", now as f64 / 1e6, crew.counter(), r.name, r.detail);
                }
''' + a)
open(p, 'w').write(s)
