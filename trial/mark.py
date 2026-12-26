# TRIAL, never merged: says each time the narrow refusal is given.
p='v2/crates/worldd/src/assembly.rs'; s=open(p).read(); a="            *unfed = Some(Unfed::Carrier);\n"; assert s.count(a)==1
open(p,'w').write(s.replace(a, a+'            eprintln!("worldd: no clear way: THROUGH CARRIER {} from {:?} to {:?}", c.body.counter(), from.0, via.0);\n'))
