# TRIAL: how many maps a way may lose before one waits for it, and the times of each pick-up and set-down.
import sys
most=sys.argv[1]
def edit(p,reps):
    s=open(p).read()
    for a,b,n in reps:
        assert s.count(a)==n,(p,s.count(a),a[:80]); s=s.replace(a,b)
    open(p,'w').write(s)
A='crates/worldd/src/answers.rs'
edit('crates/worldd/src/acts.rs',[
 ('const WAY_LOST_MOST: usize = 2;','const WAY_LOST_MOST: usize = %s;'%most,1),
 ('''            self.lost.remove(&key);
            return Some(answer);''','''            crate::answers::trial(&format!("F {}", self.lost.get(&key).copied().unwrap_or(0)));
            self.lost.remove(&key);
            return Some(answer);''',1),
])
edit(A,[
 ('        self.open.insert(\n            id,\n','        trial(&format!("B {}", id.counter()));\n        self.open.insert(\n            id,\n',2),
 ('        let mut turns = self.turns.borrow_mut();\n        let new = InLine {','        trial(&format!("I {:?}", job.turn().map(|t| t.act().counter())));\n        let mut turns = self.turns.borrow_mut();\n        let new = InLine {',1),
 ('        let turn = job.turn();\n        match q.sent(job) {','        let turn = job.turn();\n        trial(&format!("O {:?} {}", turn.map(|t| t.act().counter()), matches!(turn, Some(Turn::Edit(_) | Turn::Undo(_)))));\n        match q.sent(job) {',1),
 ('        let Some(o) = self.open.remove(&id) else {\n            return;\n        };\n        self.walks.remove(&id);','        let Some(o) = self.open.remove(&id) else {\n            return;\n        };\n        trial(&format!("E {}", id.counter()));\n        self.walks.remove(&id);',1),
 ('        .contains(&true);\n    }\n','        .contains(&true);\n        if self.maps_wait {\n            trial(&format!("W {}", self.ways_first.len()));\n        }\n    }\n',1),
 ('impl Turns {\n','''pub(crate) fn trial(said: &str) {
    use std::io::Write;
    static TO: std::sync::OnceLock<std::sync::Mutex<std::fs::File>> = std::sync::OnceLock::new();
    let to = TO.get_or_init(|| {
        let mut o = std::fs::OpenOptions::new();
        std::sync::Mutex::new(o.create(true).append(true).open("/tmp/line.txt").unwrap())
    });
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let _ = to.lock().unwrap().write_all(format!("{ms} {said}\\n").as_bytes());
}

impl Turns {
''',1),
])

if len(sys.argv)>2:
    # The next edit waits in the line until the ways asked for on the last edit's map are found; others pass it.
    edit('crates/worldd/src/acts.rs',[
     ("    /// Whether `way` is asked for still, and not found.\n    pub(crate) fn way_waits(","""    /// Every way asked for on `map` and not found yet.
    pub(crate) fn ways_open(&self, map: &Arc<Versions>) -> Vec<WayAsked> {
        let p = self.planning.borrow();
        let open = p.current.iter().filter(|(k, (_, m))| Arc::ptr_eq(m, map) && !p.answers.contains_key(*k));
        open.map(|(k, (q, _))| (*k, q.generation)).collect()
    }

    /// Whether `way` is asked for still, and not found.
    pub(crate) fn way_waits(""",1),
    ])
    edit(A,[
     ("    ways_first: Vec<acts::WayAsked>,\n","    ways_first: Vec<acts::WayAsked>,\n    edit_at: Option<i64>,\n    edit_ways: Vec<acts::WayAsked>,\n",1),
     ("        ways_first: Vec::new(),\n","        ways_first: Vec::new(),\n        edit_at: None,\n        edit_ways: Vec::new(),\n",1),
     ("        self.edits(now);\n        self.undos(now);\n        self.wears(now);\n","        let parts = self.parts.len();\n        self.edits(now);\n        self.undos(now);\n        if self.parts.len() > parts {\n            self.edit_at = Some(n);\n        }\n        self.wears(now);\n",1),
     ("        let next = self.map_turn();\n","        let next = self.map_turn(n);\n",1),
     ("    fn map_turn(&mut self) -> Option<CheckJob> {\n","""    fn edits_hold(&mut self, n: i64) -> bool {
        let (Some(at), Some(b)) = (self.edit_at, &self.bodies) else {
            return false;
        };
        if n == at {
            return true;
        }
        if n == at + 1 {
            self.edit_ways = self.forms.ways_open(&b.form_map);
        }
        self.edit_ways.retain(|w| self.forms.way_waits(w));
        !self.edit_ways.is_empty() && n <= at + WAYS_FIRST
    }

    fn map_turn(&mut self, n: i64) -> Option<CheckJob> {
        let hold = self.edits_hold(n);
        if let Some(q) = &self.edits {
            let mut turns = q.turns.borrow_mut();
            turns.hold = hold;
            if hold && turns.line.iter().any(|w| w.job.edits()) {
                trial("H");
            }
        }
""",1),
     ("    beside: BTreeMap<Id, Id>,\n}","    beside: BTreeMap<Id, Id>,\n    hold: bool,\n}",1),
     ("        let stands = |w: &InLine| {\n            part(w)","        let hold = self.hold;\n        let stands = |w: &InLine| {\n            hold && w.job.edits() || part(w)",1),
    ])
