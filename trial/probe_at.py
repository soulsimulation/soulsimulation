# Measuring only: which walk a build's crew is sent on, each once, to a file of the test machine.
p = 'v2/crates/worldd/src/steps.rs'
s = open(p).read()
a = '''                            let (m, ground, at, face) = match next {
                                ApproachWalk::Lead(m, g, p, q) => (m, g, p, q),
'''
assert s.count(a) == 1
s = s.replace(a, '''                            {
                                use std::io::Write;
                                let (k, p) = match &next {
                                    ApproachWalk::Lead(_, _, p, _) => ("lead", Some(*p)),
                                    ApproachWalk::Leg(_, _, p, _) => ("leg", Some(*p)),
                                    ApproachWalk::Passage(..) => ("passage", None),
                                };
                                let hint = self.asm.as_ref().and_then(|x| x.approaches.get(&a));
                                let hint = hint.map(|h| format!("{:?}", h.approach));
                                let f = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/n2-at.log");
                                if let Ok(mut f) = f {
                                    let _ = writeln!(f, "PROBE-AT {:.2} {} {p:?} of {hint:?}", now as f64 / 1e6, k);
                                }
                            }
''' + a)
open(p, 'w').write(s)
