# Measuring only: the time a pass spends on finding who goes to a place in another's stead.
p = 'v2/crates/worldd/src/steps.rs'
s = open(p).read()
for a, b in [
    ('''                    if next.is_err() {
                        let kept = |m: &Member| {
''', '''                    if next.is_err() {
                        let t0 = std::time::Instant::now();
                        let kept = |m: &Member| {
'''),
    ('''                            .min_by_key(|w| w.0);
                        if let Some((_, order, work)) = instead {
''', '''                            .min_by_key(|w| w.0);
                        eprintln!("PROBE-SWAP {} {}", t0.elapsed().as_micros(), instead.is_some());
                        if let Some((_, order, work)) = instead {
'''),
]:
    assert s.count(a) == 1, a
    s = s.replace(a, b)
open(p, 'w').write(s)
