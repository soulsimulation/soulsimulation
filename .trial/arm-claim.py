p='crates/directoryd/src/directory/mod.rs'; s=open(p).read()
for a,b in [("            fits(from)?;\n",""),("        Ok(Claim {\n            takeover,","        fits(takeover.from)?;\n        Ok(Claim {\n            takeover,")]:
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
open(p,'w').write(s)
