# TRIAL, never merged: says each time a straight way would go into a carrier who stands, and what is done instead.
p='v2/crates/worldd/src/assembly.rs'; s=open(p).read()
def put(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
put("                    in_carrier = rests.then(into).flatten();\n","""                    let rd = into();
                    in_carrier = rests.then_some(rd).flatten();
                    if let Some(c) = rd {
                        eprintln!("worldd: no clear way: THROUGH CARRIER {} {} rests {rests} walkers {} from {:?} to {:?}", pk.as_str(), c.counter(), w.len(), from.0, end.0);
                    }
""")
put("                match fed {\n                    Ok(f) => {\n","""                if in_carrier.is_some() {
                    eprintln!("worldd: no clear way: INSTEAD {} {}", pk.as_str(), match &fed { Ok(f) => format!("fed over, via {:?}, {} walk", f.via.0, f.walks.len()), Err(r) => format!("refused {} {}", r.name, r.detail.chars().take(160).collect::<String>()) });
                }
                match fed {
                    Ok(f) => {
""")
open(p,'w').write(s)
