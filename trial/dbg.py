# TRIAL, never merged: what a crew that fetches a part down does.
def sub(p, a, b, n=1):
    s = open(p).read(); assert s.count(a) == n, (p, a, s.count(a)); open(p, 'w').write(s.replace(a, b))
E = 'v2/crates/worldd/src/engine.rs'
s = open(E).read()
i = s.index('fn feed_out('); j = s.index('/// Installed material on `ground` as a part going')
f = s[i:j]
f = f.replace('why.get_or_insert(', 'rd_why(&mut why, lies_in.is_some(), ').replace('None => {\n                    return Ok(Some(FedOut {', 'None => {\n                    if lies_in.is_some() { eprintln!("RD FEED found from {fv:?} {kv:?} side {side}"); }\n                    return Ok(Some(FedOut {')
s = s[:i] + f + s[j:]
s += '''
fn rd_why(why: &mut Option<String>, on: bool, said: String) {
    static LAST: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    if on {
        let mut last = LAST.lock().unwrap();
        if !last.contains(&said) {
            eprintln!("RD FEED {said}");
            last.push(said.clone());
        }
    }
    why.get_or_insert(said);
}
pub(crate) fn rd_say(said: String) {
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let mut last = LAST.lock().unwrap();
    if *last != said {
        eprintln!("{said}");
        *last = said;
    }
}
'''
open(E, 'w').write(s)
sub(E, "        let rings = places.len();\n", '''        let rings = places.len();
        rd_say(format!("RD BESIDE {why} straight {straight} below {below} up {:?} here {here:?} places {places:?} hoist {:?} track {:?}", up.as_ref().map(|u| (u.floor, u.far)), carry.hoist.map(|h| h.phase), carry.track.last()));
''')
P = 'v2/crates/worldd/src/steps.rs'
sub(P, "            let (job, places) = match work {\n                Ok(v) => v,\n                Err(r) => {\n                    if child.is_none()", '''            if let Some(a) = child {
                let k = self.carries.get(&a);
                super::rd_say(format!(
                    "RD CREW {} took {} members {} everyone {} kept {:?} working {} landing {} carry {:?} holds {:?} no_ground {} said {:?}",
                    a.counter(), self.fetches.took(a), self.activities.members(a).map_or(0, |m| m.len()), self.activities.everyone(a).map_or(0, |m| m.len()),
                    self.kept.get(&a), self.working(c, a, now), self.carry_landings.contains_key(&a),
                    k.map(|k| (k.hoist.map(|h| h.phase), k.lowering(), k.track.last().map(|t| t.1))), holds_on(&tree, a).map(|h| (h.phase, h.holds.iter().map(|x| x.body.counter()).collect::<Vec<_>>())), self.no_ground.contains(&a),
                    work.as_ref().err().map(|e| (e.refusal.name, e.refusal.detail.chars().take(200).collect::<String>())),
                ));
            }
            let (job, places) = match work {
                Ok(v) => v,
                Err(r) => {
                    if child.is_none()''')
A = 'v2/crates/worldd/src/assembly.rs'
sub(A, "            let delay = if let Some((last, _)) = &mut s.paused {", '''            if s.paused.is_some() || s.blocked.is_some() {
                crate::engine::rd_say(format!("RD HELD part {} at {:?} paused {} by {:?} blocked {:?}", s.part.counter(), s.checked.1.0, s.paused.is_some(), s.paused_by, s.blocked.as_ref().map(|w| (w.refusal.name, w.refusal.detail.clone()))));
            }
            let delay = if let Some((last, _)) = &mut s.paused {''')
