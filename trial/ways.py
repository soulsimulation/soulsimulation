import os
p='v2/crates/worldd/tests/edit_served/member_sheets.rs'; s=open(p).read()
s=s.replace("bodies: Option<[&str; 5]>, slope: bool)","bodies: Option<[&'static str; 5]>, slope: bool)")
a="        (x / 1000 - 9, z / 1000),\n"; assert s.count(a)==1
s=s.replace(a,"        { let v: Vec<i64> = std::env::var(\"START\").unwrap_or(\"-9,0\".into()).split(',').map(|v| v.parse().unwrap()).collect(); (x / 1000 + v[0], z / 1000 + v[1]) },\n")
s+='''
#[test]
fn trial_pair() {
    let v = std::env::var("BODIES").unwrap();
    let b: Vec<&'static str> = v.split(',').map(|x| &*x.to_owned().leak()).collect();
    let tag = format!("pair-{}-{}", v.replace(',', "-"), std::env::var("START").unwrap_or_default().replace(',', "_"));
    let one = open_as(FIRST, &tag, 5, 1, Some(b.try_into().unwrap()), false);
    let from = world_tick(&one.row.w);
    let mut put = false;
    while world_since(&one.row.w, from) < Duration::from_secs(300) {
        if one.in_place() { put = true; break; }
        pass(&one.row.w, Duration::from_secs(1));
    }
    println!("PAIR {v} {:?} {:?} {}", std::env::var("START"), world_since(&one.row.w, from), if put { "IN PLACE" } else { "NOT" });
    println!("told:\\n{}", one.told().join("\\n"));
}
'''
open(p,'w').write(s)
if os.environ.get("PROBE"):
    p='v2/crates/worldd/src/engine/hand_up.rs'; s=open(p).read()
    a="        let mut served: Vec<Option<Option<T>>> = vec![None; ways.len()];\n"; assert s.count(a)==1
    s=s.replace(a,a+'''        {
            use std::io::Write;
            let all = tries(axis, load.half_length + 2 * GRIP_REACH);
            let n1 = all.iter().filter(|d| near(**d)).count();
            let mut out = format!("WAYS plan {:?} axis {axis:?} middle {middle:?} feet {feet:?} tries {} near {n1} nofloor {}\\n", goes.at.0, all.len(), ways.len());
            for (h, f) in hands.iter().zip(feet) {
                let body = b.runner.controller.body(*h);
                let (mut ok, mut spot, mut off_) = (0, 0, 0);
                for d in &ways {
                    let p = Vec3::new(middle.x + d.x + f.x, goes.level, middle.z + d.z + f.z);
                    match body.and_then(|m| b.town.walk_spot(m, goes.ground, p)) {
                        None => spot += 1,
                        Some(q) if off(p, q) > i128::from(skills::route::AT_SPOT).pow(2) => off_ += 1,
                        Some(_) => ok += 1,
                    }
                }
                out += &format!("  hand {} {:?}: stands {ok}, no spot {spot}, off {off_}\\n", replica::world_model::show(*h), b.runner.controller.build(*h));
            }
            for (in_steps, room) in [(false, ROOM), (false, 0), (true, ROOM), (true, 0)] {
                let (mut st, mut sv, mut cl) = (0, 0, 0);
                let mut ex = Vec::new();
                for &from in &ways {
                    let raised = match in_steps { false => Some(from).filter(|d| stands(*d, room)), true => farther(from, room) };
                    let Some(raised) = raised else { continue };
                    st += 1;
                    let n = (off(from, Vec3::ZERO).isqrt() / BESIDE_STEP as i128) as usize + 1;
                    let rests = |k| node_bears(&fixed, load, goes.level, beside(Way::point(from, k, n), node.0.y)).unwrap_or(false);
                    if serves(&Way { from, rests: (0..=n).map(rests).collect() }).is_none() { if ex.len() < 4 { ex.push(format!("unserved {from:?} from {raised:?}")); } continue }
                    sv += 1;
                    let (low, high) = (goes.level + load.carried, beside(raised, node.0.y));
                    let clear = |a, b| node_way(&fixed, load, goes.level, a, b);
                    let (u, i) = (clear(beside(raised, low), high), clear(high, node));
                    if u.is_ok() && i.is_ok() { cl += 1; if cl == 1 { ex.push(format!("GOOD {from:?} from {raised:?}")); } }
                    else if ex.len() < 8 { ex.push(format!("shut {from:?} from {raised:?} up {} in {}", u.is_ok(), i.is_ok())); }
                }
                out += &format!("  steps {in_steps} room {room}: stands {st}, served {sv}, clear {cl} {ex:?}\\n");
            }
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::var("WAYS").unwrap_or("/tmp/ways.log".into())) { let _ = f.write_all(out.as_bytes()); }
        }
''')
    open(p,'w').write(s)
