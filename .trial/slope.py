import re,sys
W='v2/crates/'
p=W+'sim/src/edit/terrain/tests.rs'; t=open(p).read()
t=t.replace('fn field() -> Import {\n','fn field() -> Import {\n    field_of(&flat)\n}\n\nfn field_of(h: &dyn Fn(i64, i64) -> i64) -> Import {\n',1)
assert t.count('let (h, c) = tile(tx, tz, &flat);')==1
t=t.replace('let (h, c) = tile(tx, tz, &flat);','let (h, c) = tile(tx, tz, h);')
t+='''
/// Measured for the trial: a walk past the corner of a steep block, a body standing off that corner, on ground that rises
/// `SLOPE` mm a metre along x.
#[test]
fn n23_a_body_at_a_corner_on_a_slope() {
    for slope in [0i64, 1, 2, 5, 10, 30] {
        let h = move |i: i64, j: i64| {
            let block = (20..=28).contains(&i) && (20..=28).contains(&j);
            (i - 24) * slope + if block { 4000 } else { 0 }
        };
        let town = || {
            let im = field_of(&h);
            let header = Header::read(&log(&im).0).unwrap();
            let next = im.tree.to_state().next;
            let ground = im.nodes["ground"];
            let t = Town::new(im.tree, ground, Doors::new(header, im.rules, next)).expect("the town");
            (t, ground)
        };
        let (one, other) = ([25 * M, 17 * M], [17 * M, 25 * M]);
        let corner = [19 * M, 19 * M];
        let go = |from: [i64; 2], to: [i64; 2], stands: Option<[i64; 2]>| {
            let (mut t, ground) = town();
            let mut c = Runner::new(TICK);
            let frame = Frame { node: ground, slot: None };
            let put = |t: &Town, who, p: [i64; 2]| {
                t.surfaces[&ground]
                    .place(who, frame, Vec3::new(p[0], 0, p[1]), Quat::IDENTITY)
                    .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail))
            };
            if let Some(p) = stands {
                let b = put(&t, id(2), p);
                c.add_body(humanoid(), b).unwrap();
            }
            let b = put(&t, id(1), from);
            walk(&mut c, &mut t, b, Vec3::new(to[0], 0, to[1]));
            let mut path = Vec::new();
            while c.running(id(1)) && path.len() < 700 {
                c.tick(&mut t).unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
                let p = c.controller.body(id(1)).unwrap().pose.position;
                path.push([p.x, p.z]);
            }
            let how = c.ended.get(&id(1)).map(|(_, p)| format!("{p:?}"));
            (path, how)
        };
        let d = |a: [i64; 2], b: [i64; 2]| {
            (i128::from(a[0] - b[0]).pow(2) + i128::from(a[1] - b[1]).pow(2)).isqrt() as i64
        };
        let (alone, how) = go(one, other, None);
        let near = *alone.iter().min_by_key(|p| d(**p, corner)).unwrap();
        println!("N23 slope {slope}: alone {} ticks {how:?}, nearest the corner {near:?}", alone.len());
        for off in [100i64, 250] {
            let l = d(near, corner).max(1);
            let b = [0, 1].map(|k| near[k] + (near[k] - corner[k]) * off * 1000 / l);
            for (from, to) in [(one, other), (other, one)] {
                let (path, how) = go(from, to, Some(b));
                let met = path.iter().position(|p| d(*p, b) <= 460_000);
                let past = path
                    .iter()
                    .position(|p| d(*p, to) + 300_000 < d(b, to) && d(*p, b) > 300_000);
                let least = path.iter().map(|p| d(*p, b)).min().unwrap_or(0) / 1000;
                println!(
                    "N23 slope {slope} mm a m, off {off}, back {}: past after {:?} ticks, ended {how:?} at {}, nearest {least} mm",
                    from == other,
                    met.zip(past).map(|(a, b)| b as i64 - a as i64),
                    path.len()
                );
            }
        }
    }
}
'''
open(p,'w').write(t)
