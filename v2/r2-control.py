import sys
p='crates/sim/src/walk/town.rs'
s=open(p).read()
def put(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a)
    s=s.replace(a,b)
w=sys.argv[1]
if w=='astray':
    put("        if !l.check.is_multiple_of(LEAVE) {","        if l.check < u32::MAX || !l.check.is_multiple_of(LEAVE) {")
if w=='short':
    put("            let (_, led) = self.round_lying(body, &mut points, None);","            let led = if dist2_xz(p, [to.x, to.z]) < sq(2_500_000) { Vec::new() } else { self.round_lying(body, &mut points, None).1 };")
if w in ('leave','both'):
    put("        Ok(along(p) && !along(from))","        let _ = along(from) || along(p);\n        Ok(false)")
if w=='both':
    put("            let (_, led) = self.round_lying(body, &mut points, None);","            let led = if dist2_xz(p, [to.x, to.z]) < sq(2_500_000) { Vec::new() } else { self.round_lying(body, &mut points, None).1 };")
if w=='slope':
    put("[b.pose.position.x, b.pose.position.z] == from\n                && Controller::probe(","({ let q=[b.pose.position.x, b.pose.position.z]; if q != from { println!(\"\\n#R2 landed {q:?} for {from:?}\"); } q == from })\n                && Controller::probe(")
    put(".is_ok_and(|b| [b.pose.position.x, b.pose.position.z] == to)",".is_ok_and(|b| { let q=[b.pose.position.x, b.pose.position.z]; if q != to { println!(\"\\n#R2 probed {q:?} for {to:?}\"); } q == to })")
    put("        let mut led = Vec::new();\n        let pieces = self.lying_about(body, points);","        let mut led = Vec::new();\n        let pieces = self.lying_about(body, points);\n        println!(\"\\n#R2 {} pieces about\", pieces.len());")
open(p,'w').write(s)
