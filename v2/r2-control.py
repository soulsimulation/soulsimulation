p='crates/worldd/src/steps.rs'
s=open(p).read()
a='if r.name == super::raise::ARC_BLOCKED_REFUSAL)'
assert s.count(a)==1
s=s.replace(a,'if r.name == super::raise::ARC_BLOCKED_REFUSAL\n                && self.asm.as_ref().is_none_or(|asm| asm.skipped_fact(r).is_none()))')
open(p,'w').write(s)
