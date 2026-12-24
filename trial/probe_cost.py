# Measuring only: what a tall body's ways cost: the stretches tried and the time of each search, and of each step past somebody standing.
def sub(p, pairs):
    s = open(p).read()
    for a, b in pairs:
        assert s.count(a) == 1, (p, a)
        s = s.replace(a, b)
    open(p, 'w').write(s)


sub('v2/crates/sim/src/walk/town.rs', [
    ('''        let walks = |a: [i64; 2], b: [i64; 2]| {
            let [x, z] = [b[0] - a[0], b[1] - a[1]];
''', '''        let (t0, tries) = (std::time::Instant::now(), std::cell::Cell::new(0));
        let walks = |a: [i64; 2], b: [i64; 2]| {
            tries.set(tries.get() + 1);
            let [x, z] = [b[0] - a[0], b[1] - a[1]];
'''),
    ('''ends.iter().copied().find_map(way);
''', '''ends.iter().copied().find_map(way);
        eprintln!("PROBE-WAY-COST {} {}", tries.get(), t0.elapsed().as_micros());
'''),
])
sub('v2/crates/sim/src/host/held_route.rs', [
    ('''    let still = standing(controller, town, me);
''', '''    let t0 = std::time::Instant::now();
    let still = standing(controller, town, me);
'''),
    ('''    past(from, aim, &ahead, &obstacles, |a, b| match low {
        true => town.walks(me, a, b),
        false => town.clear_level_from(me, a, b),
    })
''', '''    let r = past(from, aim, &ahead, &obstacles, |a, b| match low {
        true => town.walks(me, a, b),
        false => town.clear_level_from(me, a, b),
    });
    if low {
        eprintln!("PROBE-STILL {}", t0.elapsed().as_micros());
    }
    r
'''),
])
