# Measuring only: how a tall body's way round what hangs low was looked for, and why each walk ended.
p = 'v2/crates/sim/src/walk/town.rs'
s = open(p).read()
a = '''        ends.into_iter()
            .find_map(|end| super::under::round(from, end, &by, |a, b| self.walks(body, a, b)))
'''
assert s.count(a) == 1
s = s.replace(a, '''        let found: Option<Vec<[i64; 2]>> = ends.iter().copied()
            .find_map(|end| super::under::round(from, end, &by, |a, b| self.walks(body, a, b)));
        eprintln!(
            "PROBE-WAY {} from {from:?} to {to:?} line {points:?} rings {} corners {} first {:?} found {found:?}",
            body.id.counter(), rings.len(), by.len(),
            by.iter().filter(|p| self.walks(body, from, **p)).count(),
        );
        if found.is_none() {
            eprintln!("PROBE-WAY   rings {rings:?}");
            let ends_at: Vec<_> = by.iter().filter(|p| self.walks(body, **p, ends[0])).collect();
            eprintln!("PROBE-WAY   by {by:?} last {ends_at:?}");
        }
        found
''')
open(p, 'w').write(s)
p = 'v2/crates/sim/src/host/mod.rs'
s = open(p).read()
a = '''            self.ended.insert(*who, (self.now, p.clone()));
'''
assert s.count(a) == 1
s = s.replace(a, '''            if let Progress::Failed(n) = &p {
                eprintln!("PROBE-END {:.2} {} {n:?}", self.now as f64 / 1e6, who.counter());
            }
''' + a)
open(p, 'w').write(s)
