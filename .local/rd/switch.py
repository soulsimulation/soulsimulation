# the trial's switch: the way the writer had before this change, for one thread
import sys
p='v2/crates/replica/src/stream/public.rs'; s=open(p).read()
a="&& w.len() > WHOLE_MOST)"; assert s.count(a)==1
s=s.replace(a,"&& w.len() > WHOLE_MOST && !OLD_WAY.get())")
s+="\nthread_local! {\n    /// A trial's.\n    pub static OLD_WAY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };\n}\n"
open(p,'w').write(s)
p='v2/tools/archive/tests/large_ground.rs'; s=open(p).read()
s=s.replace('#[path = "large_ground/dug.rs"]\nmod dug;\n','#[path = "large_ground/dug.rs"]\nmod dug;\n#[path = "large_ground/rd.rs"]\nmod rd;\n',1); assert 'mod rd;' in s
open(p,'w').write(s)
