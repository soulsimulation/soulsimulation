# trial only: prints what the way on of an arg-missing costs in a world the size of Eden
def edit(p, a, b):
    s = open(p).read(); assert s.count(a) == 1, a; open(p, 'w').write(s.replace(a, b))
edit('crates/worldd/src/acts.rs', "        Err(self.with_a_way(on, act, told))\n", """        if std::env::var_os("TIME_WAYS").is_some() {
            for n in 0..6 {
                let fresh = OnceLock::new();
                let on = ways::On { near: if n % 2 == 0 { &fresh } else { on.near }, out: &Default::default(), ..on };
                let t = std::time::Instant::now();
                let said = self.with_a_way(on, act, told.clone());
                println!("#9990 time {n}: {} us, places {}: {}", t.elapsed().as_micros(), if n % 2 == 0 { "read afresh" } else { "kept (1st: read)" }, said.refusal.detail);
            }
            let t = std::time::Instant::now();
            let here = Here::of(tree, &self.kinds, now);
            println!("#9990 time of reading the places alone: {} us", t.elapsed().as_micros());
            drop(here);
        }
        Err(self.with_a_way(on, act, told))
""")
s = open('crates/worldd/tests/acts/place_on_another.rs').read()
i = s.index('fn i9990_a_hold_and_a_thing_left_out'); body = s[i:]
kinds = body[body.index('    let form = |text'):body.index('    let world = |more')]
s += '''
#[test]
fn zz_time_of_a_way_in_a_world_as_large_as_eden() {
''' + kinds + '''    let wave_used = &wave; let _ = wave_used;
    let mut more = Vec::new();
    for n in 0..9_600u64 {
        let (x, z) = ((n % 98) as i64 - 49, (n / 98) as i64 - 49);
        let mut t = create(id(100_000 + n), TRAY, ground(), spot(x * 2_500_000 + 700_000, z * 2_500_000 + 900_000));
        if let Change::Create { fields, .. } = &mut t.1 { fields.insert(28, Value::Bool(true)); }
        more.push(t);
    }
    let mut w = Laid::of_kinds(laid_out(false, &[], more), Mem::with(Vec::new()), town, kinds());
    let (_, words) = w.one(1, 40, w1(), "test:look_over", w1(), none()).expect_err("nothing named");
    println!("#9990 timed: {words}");
    w.run.stop();
}
'''
open('crates/worldd/tests/acts/place_on_another.rs', 'w').write(s)
