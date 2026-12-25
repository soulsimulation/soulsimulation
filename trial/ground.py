p='v2/crates/worldd/src/engine/hand_up.rs'; s=open(p).read()
a="            .chain(goes.decks.iter().map(|d| d.node))\n"
assert s.count(a)==1
open(p,'w').write(s.replace(a,""))
