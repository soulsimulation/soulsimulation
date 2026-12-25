import os, re
p='v2/crates/worldd/src/bodies.rs'; s=open(p).read()
s,n=re.subn(r"\n    place_moves: BTreeMap<", "\n    pub(crate) place_moves: BTreeMap<", s); assert n==1
open(p,'w').write(s)
p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
a="if self.hand_up_plans.put_off() {\n                        b.looks_on"; assert s.count(a)==1
s=s.replace(a,"if self.hand_up_plans.put_off() {\n"+'eprintln!("PUTOFF {now} {} walk", b.place_moves.keys().filter(|k| k.0 == activity).count());\n                        b.looks_on')
if os.environ["ARM"].endswith("-off"):
    s,n=re.subn(r"\n *b\.looks_on\n *\.extend\(members[^;]*;", "", s); assert n==1
open(p,'w').write(s)
p='v2/crates/worldd/src/engine/hand_up.rs'; s=open(p).read()
if os.environ["ARM"].endswith("-ground"):
    s,n=re.subn(r"\n *\.chain\(goes\.decks\.iter\(\)\.map\(\|d\| d\.node\)\)", "", s); assert n==1
open(p,'w').write(s)
