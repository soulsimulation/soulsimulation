p='v2/crates/worldd/src/steps.rs'; s=open(p).read()
a="let short = least.saturating_sub(members.len()) as u64;"
assert s.count(a)==1
s=s.replace(a,"let _ = least; let short: u64 = roles.iter().map(|r| r.least.saturating_sub(members.iter().filter(|m| m.role == r.name).count()) as u64).sum();")
open(p,'w').write(s)
