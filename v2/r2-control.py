# The rule as it was before: only what the tick made counts, not what it took.
p='v2/crates/sim/src/forms/amounts.rs'
s=open(p).read()
a="""pub fn in_slot_now(tree: &Tree, out: &[Effect], parent: Id, slot: u64) -> Option<Id> {
    View { tree, out }.occupant(parent, slot)
"""
b="""pub fn in_slot_now(tree: &Tree, out: &[Effect], parent: Id, slot: u64) -> Option<Id> {
    let made: Vec<Effect> = out.iter().filter(|e| matches!(e.body, Body::Changes(_))).cloned().collect();
    View { tree, out: &made }.occupant(parent, slot)
"""
assert s.count(a)==1
open(p,'w').write(s.replace(a,b))
