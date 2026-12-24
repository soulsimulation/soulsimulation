# TRIAL: how long the line is, and what had changed when a map was not written.
def edit(p,reps):
    s=open(p).read()
    for a,b,n in reps:
        assert s.count(a)==n,(p,s.count(a),a[:90]); s=s.replace(a,b)
    open(p,'w').write(s)
A='crates/worldd/src/answers.rs'
edit(A,[
 ('            false => turns.line.push_back(new),\n        }\n','            false => turns.line.push_back(new),\n        }\n        trial(&format!("L {}", turns.line.len()));\n',1),
 ('        Some(self.line.remove(at)?.job)\n','        let job = self.line.remove(at)?.job;\n        trial(&format!("L {}", self.line.len()));\n        Some(job)\n',1),
 ('                keep(&mut checked);\n                // #10418: somebody walked by,','                trial(&format!("S set-down {}", r.name));\n                keep(&mut checked);\n                // #10418: somebody walked by,',1),
 ('            if let Some(r) = stale {\n                if let Ok(Some(m)) = &mut checked {\n                    kept.push(std::mem::take(&mut m.surfaces));\n                }\n                if h.tries < HELD_TRIES','            if let Some(r) = stale {\n                trial(&format!("S pick-up {}", r.name));\n                if let Ok(Some(m)) = &mut checked {\n                    kept.push(std::mem::take(&mut m.surfaces));\n                }\n                if h.tries < HELD_TRIES',1),
])
edit('crates/worldd/src/bodies.rs',[
 ('        if now != prepared {\n            return Ok(Some(current));','''        let was: BTreeMap<_, _> = maps.rebinds.iter().map(|t| (t.before.moved.id, &t.before)).collect();
        let why = |b: &sim::controller::BuildBasis| match was.get(&b.moved.id) {
            None => "came",
            Some(o) => o.differs(b),
        };
        let trial_why = || {
            let mut all: Vec<&str> = current.iter().map(why).filter(|w| !w.is_empty()).collect();
            all.extend(prepared.difference(&now).map(|_| "left"));
            all.sort();
            all.dedup();
            crate::answers::trial(&format!("D {} of {}", all.join("+"), prepared.len()));
        };
        if now != prepared {
            trial_why();
            return Ok(Some(current));''',1),
 ('            Err(r) if r.name == "edit.body-stale" && r.detail == sim::controller::BODY_MOVED => {\n                return Ok(Some(current));','            Err(r) if r.name == "edit.body-stale" && r.detail == sim::controller::BODY_MOVED => {\n                trial_why();\n                return Ok(Some(current));',1),
 ('            sim::controller::Certified::WalkedOn => Ok(Some(current)),','            sim::controller::Certified::WalkedOn => {\n                trial_why();\n                Ok(Some(current))\n            }',1),
])
edit('crates/sim/src/controller/mod.rs',[
 ('impl BuildBasis {\n','''impl BuildBasis {
    /// TRIAL: the first of what differs between two bases of one body.
    pub fn differs(&self, o: &BuildBasis) -> &'static str {
        if self.build != o.build {
            "build"
        } else if self.claims != o.claims {
            "claims"
        } else if self.gliding != o.gliding {
            "glide"
        } else if self.track.is_some() != o.track.is_some() {
            "track-begun-or-ended"
        } else if self.track != o.track {
            "track"
        } else if self.moved.pose.frame != o.moved.pose.frame || self.moved.pose.support != o.moved.pose.support {
            "frame"
        } else if self.moved.pose.position != o.moved.pose.position {
            "walked"
        } else {
            ""
        }
    }

''',1),
])
