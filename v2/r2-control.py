p='crates/worldd/src/places.rs'
s=open(p).read()
a='            return room || !near.iter().any(|s| crosses(s, p, at));'
assert s.count(a)==1
s=s.replace(a,'            if room {\n                return reaches_thing(p, slot, (own, near), false);\n            }\n            return !near.iter().any(|s| crosses(s, p, at));')
open(p,'w').write(s)
