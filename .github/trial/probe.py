"""TRIAL, never merged: how long filing the touched things takes on the clock, and how many are filed."""
import os
p='v2/crates/worldd/src/bodies.rs'; s=open(p).read()
log='''
        {
            use std::io::Write;
            let took = began.elapsed().as_nanos() as f64 / 1e3;
            if let Ok(to) = std::env::var("REFILE_LOG") {
                let mut f = std::fs::OpenOptions::new().append(true).open(to).unwrap();
                writeln!(f, "things {n} us={took}").unwrap();
            }
        }
'''
a="""        unfile(&mut self.rooms, things);
        self.file_seats(tree, things.iter().copied());
"""
assert s.count(a)==1
s=s.replace(a,"        let (began, n) = (std::time::Instant::now(), things.len());\n"+a+log)
open(p,'w').write(s)
