# TRIAL, never merged: says for each part that lies which way its set-in took, and what a carrier in that way changed.
p='v2/crates/worldd/src/assembly.rs'; s=open(p).read()
def put(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
put("        let straight = in_carrier.map_or(straight, |c| Err(into_carrier(c)));\n","""        if let Some(c) = in_carrier {
            eprintln!("worldd: TRIAL THROUGH CARRIER {} {} rests {rests} last resort {} from {:?} to {:?}", pk.as_str(), c.counter(), unclear.is_some(), from.0, end.0);
        }
        let straight = in_carrier.map_or(straight, |c| Err(into_carrier(c)));
""")
put("                match fed {\n                    Ok(f) => {\n","""                if in_carrier.is_some() {
                    eprintln!("worldd: TRIAL INSTEAD {} {}", pk.as_str(), match &fed { Ok(f) => format!("fed over, via {:?}, {} walk", f.via.0, f.walks.len()), Err(r) => format!("refused {} {}", r.name, r.detail.chars().take(160).collect::<String>()) });
                }
                match fed {
                    Ok(f) => {
""")
open(p,'w').write(s)
