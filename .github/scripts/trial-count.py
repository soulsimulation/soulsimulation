#!/usr/bin/env python3
"""Trial only, never merged (#9795): makes worldd's sync thread write, every two minutes, what the Souls' rewritten records are.
   Counts and kinds only, no ids. trial-count.py <closed.rs>"""
import re, sys
p = sys.argv[1]; s = open(p).read()
key = 'reader' if 'fn reader(&self' in s else 'soul'
call = 'let r = self.redact(tree, version, asker, records);\n'
assert s.count(call) == 1 and s.count('    /// Keeps a past redaction\'s records') == 1
s = s.replace(call, call + f'            self.trial_count(tree, self.redactions.get(&{key}).map(|(_, r)| r), &r);\n')
s = s.replace("    /// Keeps a past redaction's records", '''    /// Trial only.
    #[allow(clippy::all, clippy::pedantic, clippy::disallowed_methods)]
    fn trial_count(&self, tree: &Tree, old: Option<&Redaction>, new: &Redaction) {
        use std::io::Write as _;
        use std::sync::atomic::{AtomicU64, Ordering};
        static LAST: AtomicU64 = AtomicU64::new(0);
        let Ok(path) = std::env::var("TRIAL_COUNTS") else {
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if now < LAST.load(Ordering::Relaxed) + 120 || old.is_none() {
            return;
        }
        LAST.store(now, Ordering::Relaxed);
        let mut nodes: BTreeMap<String, u64> = BTreeMap::new();
        let mut all = 0_u64;
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            todo.extend(tree.children(h).unwrap_or_default());
            if let Some(n) = tree.node(h) {
                all += 1;
                *nodes.entry(plain(n.kind().as_str()).to_owned()).or_default() += 1;
            }
        }
        // The Souls' current copies: how many records, of how many different ones, and of which kinds of thing.
        let mut held: BTreeMap<&[u8], usize> = BTreeMap::new();
        let (mut records, mut bytes, mut room, mut distinct) = (0_usize, 0_usize, 0_usize, 0_usize);
        let mut readers: Vec<String> = Vec::new();
        let mut things: BTreeMap<Id, u64> = BTreeMap::new();
        for (_, r) in self.redactions.values() {
            readers.push(format!("[{},{}]", r.hashes.len(), r.records.len()));
            for (h, b) in &r.records {
                records += 1;
                bytes += b.len();
                room += b.capacity();
                if held.insert(h.as_slice(), b.len()).is_none() {
                    distinct += b.len();
                }
            }
            for id in r.hashes.keys() {
                *things.entry(*id).or_default() += 1;
            }
        }
        let mut kinds: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for (id, n) in &things {
            let kind = tree.handle(*id).and_then(|h| tree.node(h));
            let kind = kind.map_or("(gone)".to_owned(), |n| plain(n.kind().as_str()).to_owned());
            let k = kinds.entry(kind).or_default();
            k.0 += 1;
            k.1 += n;
        }
        let past: usize = self.made.values().map(Vec::len).sum();
        let past_also = self.made.keys().filter(|h| held.contains_key(h.as_slice())).count();
        // One Soul's copy against its last: the same things' records, and what of them differs.
        let (mut same, mut fresh, mut below) = (0_u64, 0_u64, 0_u64);
        let mut own: BTreeMap<String, u64> = BTreeMap::new();
        let map = |r: &Redaction, h: &Hash| match r.records.get(&h.to_bytes()).map(|b| decode(b)) {
            Some(Ok(d)) => match d.value {
                Value::Map(m) => m,
                _ => BTreeMap::new(),
            },
            _ => BTreeMap::new(),
        };
        let before = old.map_or(0, |o| o.hashes.len());
        for (id, h) in &new.hashes {
            let Some((o, was)) = old.and_then(|o| o.hashes.get(id).map(|w| (o, w))) else {
                fresh += 1;
                continue;
            };
            if was == h {
                same += 1;
                continue;
            }
            let (a, b) = (map(o, was), map(new, h));
            let mut mine = false;
            for n in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                if *n != 10 && a.get(n) != b.get(n) {
                    mine = true;
                    *own.entry(n.to_string()).or_default() += 1;
                }
            }
            if !mine {
                below += 1;
            }
        }
        let line = format!(
            "{{\\"at\\":{now},\\"nodes\\":{all},\\"readers\\":[{}],\\"records\\":{records},\\"bytes\\":{bytes},\\"room\\":{room},\\"different\\":{},\\"different_bytes\\":{distinct},\\"past\\":{},\\"past_bytes\\":{past},\\"past_also_current\\":{past_also},\\"last_copy\\":{{\\"before\\":{before},\\"same\\":{same},\\"new_things\\":{fresh},\\"only_a_child_differs\\":{below},\\"own_part_differs\\":{own:?}}},\\"rewritten_kinds\\":{kinds:?},\\"all_kinds\\":{nodes:?}}}",
            readers.join(","),
            held.len(),
            self.made.len(),
        );
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }

    /// Keeps a past redaction's records''')
open(p, 'w').write(s)
