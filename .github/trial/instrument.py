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
