p='v2/crates/worldd/src/engine/fit_return.rs'; s=open(p).read()
a="v.phase == grips::RELEASED\n                        || v.phase == grips::CARRY"
assert s.count(a)==1
open(p,'w').write(s.replace(a,"(v.phase == grips::RELEASED\n                        || v.phase == grips::CARRY)"))
