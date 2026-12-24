import sys
S='crates/worldd/src/shipping.rs'; V='crates/worldd/src/serve.rs'
A={
 # all that waits in one piece
 'whole':[(S,"                bytes <= SEAL_BYTES\n","                bytes < usize::MAX\n")],
 # a piece takes what has come since the last try
 'grows':[(S,"        if self.sealed == 0 {\n","        if self.sealed < usize::MAX {\n")],
 # the running shipper takes all there is
 'unbounded':[(S,"        self.on_a_thread(from, SEAL_BYTES)\n","        self.on_a_thread(from, usize::MAX)\n")],
 # the log is read from before the claim's first record
 'before':[(V,"            && at < self.from\n","            && at < self.from.min(1)\n")],
 # the end is told while records are left in the log
 'ends':[(V,"                    self.over.store(true, std::sync::atomic::Ordering::SeqCst);\n                    true\n","                    self.over.store(true, std::sync::atomic::Ordering::SeqCst);\n                    return shipping::Next::Ended;\n")],
}
for p,a,b in A[sys.argv[1]]:
    s=open(p).read(); assert s.count(a)==1,(sys.argv[1],s.count(a)); open(p,'w').write(s.replace(a,b))
