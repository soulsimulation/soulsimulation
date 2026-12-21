
p='v2/crates/worldd/src/closed.rs'
s=open(p).read()
a="""        if let Some(b) = self.redaction(asker).and_then(|r| r.records.get(hash)) {
            return Some(b.clone());
        }
        let past = self.made.get(hash)?;
"""
b="""        let past = self
            .redaction(asker)
            .and_then(|r| r.records.get(hash))
            .or_else(|| self.made.get(hash))?;
"""
assert s.count(a)==1
open(p,'w').write(s.replace(a,b))
