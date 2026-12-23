#!/usr/bin/env python3
"""Trial only, never merged (#10015): worldd says every 30 s how long making a Soul's redaction took. trial-time.py <closed.rs>"""
import sys
p = sys.argv[1]; s = open(p).read()
new = '            let r = self.redact(tree, version, asker, records)?;\n'
old = '            let r = self.redact(tree, version, asker, records);\n'
line = new if new in s else old
assert s.count(line) == 1
s = s.replace(line, '            let trial_from = std::time::Instant::now();\n' + line + '            trial_time(trial_from.elapsed(), self.redactions.len());\n')
s += '''
#[allow(clippy::all, clippy::disallowed_methods)]
fn trial_time(took: std::time::Duration, held: usize) {
    use std::io::Write as _;
    use std::sync::Mutex;
    static T: Mutex<(u64, Vec<u64>)> = Mutex::new((0, Vec::new()));
    let Ok(path) = std::env::var("TRIAL_TIMES") else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let Ok(mut t) = T.lock() else { return };
    t.1.push(u64::try_from(took.as_micros()).unwrap_or(0));
    if now < t.0 + 30 { return }
    t.0 = now;
    let mut v = std::mem::take(&mut t.1);
    v.sort_unstable();
    let line = format!("{{\\"at\\":{now},\\"held\\":{held},\\"made\\":{},\\"p50_us\\":{},\\"max_us\\":{}}}", v.len(), v[v.len() / 2], v[v.len() - 1]);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{line}"); }
}
'''
open(p, 'w').write(s)
