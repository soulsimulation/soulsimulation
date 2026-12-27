export CARGO_TARGET_DIR=$PWD/v2/target; H=$(git rev-parse HEAD~1); F="crates/worldd/src/passing.rs crates/worldd/src/acts.rs crates/worldd/src/bodies.rs crates/worldd/src/swing.rs crates/worldd/src/decks/tests/passing.rs"
cat > /tmp/measure2.py <<'PY'
# puts the time of Passing::tick into passing.rs and two measuring tests behind its tests; never committed. $1: how `tick` is called there
f='crates/worldd/src/passing.rs'; s=open(f).read()
old='    ) -> Vec<Effect> {\n'
i=s.index('    pub fn tick(\n'); j=s.index(old,i)+len(old)
s=s[:j]+'        let t0 = std::time::Instant::now();\n'+s[j:]
a='            self.doorways = Doorways::of(town);\n'; assert s.count(a)==1
s=s.replace(a,a+'            eprintln!("TIME doorways: doors {} legs {} {} us", self.doorways.ends.len(), self.doorways.at.len(), t0.elapsed().as_micros());\n')
k=s.index('town.doors.ready = Some(ready);',j); e=s.index('\n        out\n',k)
s=s[:e]+'''
        {
            use std::sync::atomic::{AtomicU64 as A, Ordering::Relaxed as R};
            static N: A = A::new(0); static SUM: A = A::new(0); static MAX: A = A::new(0); static W: A = A::new(0); static B: A = A::new(0);
            let us = t0.elapsed().as_nanos() as u64;
            let every: u64 = std::env::var("L2_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
            SUM.fetch_add(us, R); MAX.fetch_max(us, R); W.fetch_add(wanted.len() as u64, R); B.fetch_add(self.open.len() as u64, R);
            if (N.fetch_add(1, R) + 1) % every == 0 {
                eprintln!("TIME doors in a tick: mean {} us, most {} us, doors wanted {:.2} open {:.2}", SUM.swap(0, R) / every / 1000, MAX.swap(0, R) / 1000, W.swap(0, R) as f64 / every as f64, B.swap(0, R) as f64 / every as f64);
            }
        }'''+s[e:]
open(f,'w').write(s)
f='crates/worldd/src/decks/tests/passing.rs'; s=open(f).read()
s+='''
#[test]
#[ignore]
fn measure_two_hundred() {
    let mut w = W::new();
    let stool = r#"{"format":"souls-entry/1","kind":"way:stool","owner":"thing","points":{"foot":{"role":"stand","at_mm":[0,0,480]}},"slots":{"seat":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,0],"stand":"foot"}},"geometry":{"bounds_mm":[300,450,300]}}"#;
    let stool = defined::read(stool.as_bytes(), &|_| false).expect("a stool").bytes;
    let (kind, stool) = (w.define_as(gate()), w.define_as(stool));
    let put = |w: &W, n: u64, kind: &str, to: [i64; 2]| {
        let mut op = w.place((n, w.ground), kind, BTreeMap::new());
        if let Op::Place { at, .. } = &mut op {
            at.position = Vec3::new(to[0] * 1000, 0, to[1] * 1000);
        }
        op
    };
    let ring = vec![w.lay(&w.hedged, &RING), put(&w, 2, &kind, IN_SIDE)];
    let gate = w.edit(ring).unwrap()[&2];
    let (mut stools, mut no, t) = (Vec::new(), 0, std::time::Instant::now());
    for row in 0..120i64 {
        let ops = (0..100i64).map(|k| put(&w, k as u64 + 1, &stool, [8_000 + k * 1_100, -124_000 + row * 1_000])).collect();
        match w.edit(ops) {
            Ok(ids) => stools.extend(ids.into_values()),
            Err(_) => no += 1,
        }
    }
    eprintln!("TIME {} stools, {no} rows refused, {} ms", stools.len(), t.elapsed().as_millis());
    let entries = Arc::clone(&w.entries);
    let mut w = Walk::of(w, gate);
    w.r.slot_points = Some(Arc::new(move |tree, thing, slot| crate::edit_places::point_of(tree, &entries, thing, slot)));
    let ground = w.w.ground;
    for (k, stool) in stools.iter().take(100).enumerate() {
        let (k, at) = (k as i64, Vec3::new(-100_000_000 + k as i64 * 1_000_000, 0, 100_000_000));
        let on = |node, slot| replica::pose::Frame { node, slot };
        let mut sits = w.t.surfaces[&ground].place(Walk::who(1_000 + k as u64), on(ground, None), at, Quat::IDENTITY).expect("it stands");
        sits.pose.frame = on(*stool, Some(1));
        sits.pose.position = Vec3::ZERO;
        sits.pose.support = Support::Slot;
        let family = Family { name: Name::new("souls:humanoid").unwrap(), resources: Vec::new() };
        w.r.add_body(family, sits).unwrap();
    }
    for n in 0..200u64 {
        let k = n as i64;
        w.send(n + 1, [-70_000 + (k % 20) * 1_000, 67_000 + (k / 20) * 1_500], MIDDLE);
    }
    let (mut all, mut most) = (0u128, 0u128);
    for k in 0..600 {
        let t = std::time::Instant::now();
        w.step();
        let us = t.elapsed().as_micros();
        all += us;
        most = most.max(us);
        if k % 100 == 99 {
            eprintln!("TIME whole step: mean {} us, most {most} us", all / 100);
            (all, most) = (0, 0);
        }
    }
}
'''
open(f,'w').write(s)
PY
cd v2; E=0; rustup component add rustfmt clippy > /dev/null 2>&1; cargo fmt --all --check > /tmp/f.log 2>&1 && echo "format ok" || { E=1; echo "RED format"; head -30 /tmp/f.log; }
t() { cargo test --locked "$@" > /tmp/t.log 2>&1 || { E=1; echo "RED $*"; }; grep "FAILED\|^test result: .* [1-9][0-9]* passed\|^test result: FAILED\|panicked" /tmp/t.log; }
t -p worldd --lib -- passing --test-threads 3
git checkout -q ad117005ef42ff8391f4411dc61f3c9702cbeb61 -- crates/worldd/src/passing.rs; echo "== red before, on ad117005ef"; cargo test --locked -p worldd --lib -- passing --test-threads 3 2>&1 | grep "^test .*FAILED\|^test result" | sed 's/^/REDBEFORE /'; git checkout -q HEAD -- .
cargo clippy --locked -p worldd --all-targets -- -D warnings > /tmp/c.log 2>&1 && echo "clippy ok" || { E=1; echo "RED clippy"; tail -30 /tmp/c.log; }
for v in 5f8efd38366fd4fb9345e73965add1c0790dbd1b ad117005ef42ff8391f4411dc61f3c9702cbeb61 $H; do git checkout -q $v -- $F && python3 /tmp/measure2.py || E=1; echo "== $v"
 L2_EVERY=100 cargo test --locked --release -p worldd --lib -- measure_two_hundred --ignored --nocapture > /tmp/m.log 2>&1 || E=1; grep "^TIME\|test result: [oF].*[1-9] passed\|panicked\|^error" -A1 /tmp/m.log | grep -v "^--" | cut -c1-300; git checkout -q HEAD -- .; done
echo "result $E"; exit $E
