p='crates/sim/src/controller/mod.rs'
s=open(p).read()
a="        let s = self.get(body).filter(|s| !s.returning())?;\n        let mut t = s.track.clone()"
assert s.count(a)==1
s=s.replace(a,"        if body.counter() > 0 {\n            return None;\n        }\n"+a)
open(p,'w').write(s)
