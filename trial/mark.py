# TRIAL, never merged: says when the straight way was the last resort and went through a carrier.
p='v2/crates/worldd/src/assembly.rs'; s=open(p).read()
a="                                goes_into(&rest, &walkers, &[from, end], feed).is_none()\n"
if s.count(a)==1:
    s=s.replace(a,"""                                let rd = goes_into(&rest, &walkers, &[from, end], feed);
                                if let Some(c) = rd { eprintln!("worldd: TRIAL THROUGH CARRIER {} {} from {:?} to {:?}", pk.as_str(), c.counter(), from.0, end.0); }
                                rd.is_none()
"""); open(p,'w').write(s)
else: print("no mend on this layer: nothing marked")
