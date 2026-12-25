import sys
p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
a="                    if self.hand_up_plans.put_off() {\n"; assert s.count(a)==1
s=s.replace(a,a+"""                        for (of, who) in b.place_walks() {
                            if of == activity {
                                use std::io::Write;
                                let f = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/put-off.log");
                                let _ = writeln!(f.unwrap(), "{now} {} {}", show(who), b.moving(who).map_or("-".into(), show));
                            }
                        }
""")
open(p,'w').write(s)
