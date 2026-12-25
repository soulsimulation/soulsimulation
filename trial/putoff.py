import os, re
p='v2/crates/worldd/src/bodies.rs'; s=open(p).read()
s,n=re.subn(r"\n    place_moves: BTreeMap<", "\n    pub(crate) place_moves: BTreeMap<", s); assert n==1
open(p,'w').write(s)
p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
a="if self.hand_up_plans.put_off() {\n                        b.looks_on"; assert s.count(a)==1
probe='''if self.hand_up_plans.put_off() {
                        {
                            use std::io::Write;
                            let on: Vec<String> = b.place_moves.keys().filter(|k| members.iter().any(|m| m.body == k.1)).map(|k| format!("{}/{}", show(k.0), show(k.1))).collect();
                            let who = std::env::args().filter(|a| a.contains('/')).collect::<Vec<_>>().join(" ");
                            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/put-off.log") {
                                let _ = writeln!(f, "{} {now} {activity:?} {who}", on.len());
                            }
                        }
                        b.looks_on'''
s=s.replace(a,probe)
if os.environ["ARM"].endswith("-off"):
    s,n=re.subn(r"\n *b\.looks_on\n *\.extend\(members[^;]*;", "", s); assert n==1
open(p,'w').write(s)
p='v2/crates/worldd/src/engine/hand_up.rs'; s=open(p).read()
if os.environ["ARM"].endswith("-ground"):
    s,n=re.subn(r"\n *\.chain\(goes\.decks\.iter\(\)\.map\(\|d\| d\.node\)\)", "", s); assert n==1
open(p,'w').write(s)
