import sys
p,arm=sys.argv[1:]; s=open(p).read()
A={
 # never by weight
 'weight':[("    waits || past >= if low { MARK_BYTES_LOW } else { MARK_BYTES }","    waits || (past, low) == (u64::MAX, true)")],
 # a low disk changes nothing
 'low':[("past >= if low { MARK_BYTES_LOW } else { MARK_BYTES }","past >= if low { MARK_BYTES } else { MARK_BYTES }")],
 # the mark moves before the piece has landed
 'early':[("        let t0 = self.clock.now_us();\n        self.create(&key, &bytes)?;","        let t0 = self.clock.now_us();\n        if mark_due(self.stakes, self.past + self.pending_bytes as u64, (self.low)()) {\n            let last = self.first + self.pending.len() as u64 - 1;\n            self.dir.ship(&mut self.claim, last)?;\n        }\n        self.create(&key, &bytes)?;")],
 # the mark names one record too many
 'far':[("    fn move_mark(&mut self) -> R<()> {\n        self.dir.ship(&mut self.claim, self.first - 1)?;","    fn move_mark(&mut self) -> R<()> {\n        self.dir.ship(&mut self.claim, self.first)?;")],
 # a refused move is forgotten
 'forgets':[("    fn move_mark(&mut self) -> R<()> {\n","    fn move_mark(&mut self) -> R<()> {\n        (self.past, self.waits) = (0, false);\n")],
}
for a,b in A[arm]:
    assert s.count(a)==1,(arm,s.count(a)); s=s.replace(a,b)
open(p,'w').write(s)
