import sys
S='crates/worldd/src/shipping.rs'
A={
 # the mark moves only after 64 MiB, so more had landed past it than the next claim's first piece holds
 'far':[(S,"pub const MARK_BYTES: u64 = SEAL_BYTES as u64;\n","pub const MARK_BYTES: u64 = 64 << 20;\n")],
 # a stop moves no mark
 'stop':[(S,"        if asked && self.pending.is_empty() {\n","        if asked && self.pending.is_empty() && self.past == u64::MAX {\n")],
 # nor does the world's own end
 'end':[(S,"        self.mark_landed()?;\n        self.ship_checkpoint()\n","        self.ship_checkpoint()\n")],
}
for p,a,b in A[sys.argv[1]]:
    s=open(p).read(); assert s.count(a)==1,(sys.argv[1],s.count(a)); open(p,'w').write(s.replace(a,b))
