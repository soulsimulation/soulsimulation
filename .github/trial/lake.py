P='crates/worldd/tests/eden.rs'; s=open(P).read()
A='''        if off[0].is_err() {
            off[0] = driver.act("eden:rise", None, BTreeMap::new());
        }
        if off[0].is_ok() && off[1].is_err() {
            off[1] = passenger.act("eden:rise", None, BTreeMap::new());
        }
        if off.iter().all(Result::is_ok) {
            break;
        }
'''
B='''        // TRIAL: the front seat's rider gets off first and stays at the landing.
        if off[1].is_err() {
            off[1] = passenger.act("eden:rise", None, BTreeMap::new());
            println!("TRIAL front: {:?}", off[1]);
        }
        if off[1].is_ok() {
            std::thread::sleep(Duration::from_secs(3));
            let kept = driver.act_said("eden:rise", None, BTreeMap::new(), 120_000_000);
            println!("TRIAL back, somebody at the landing: {kept:?}");
            if kept.is_err() {
                let m = 6.0;
                let (x, z) = (px + (px - hx) / 3.1 * m, pz + (pz - hz) / 3.1 * m);
                let to = vec![int((x * 1e6) as i64), int(0), int((z * 1e6) as i64)];
                let to = BTreeMap::from([(1, Value::Array(to))]);
                let aside = passenger.act("eden:walk", Some(im.nodes["ground"]), to);
                println!("TRIAL steps aside: {aside:?}");
            }
            off[0] = match kept {
                Ok(v) => Ok(v),
                Err(_) => driver.act("eden:rise", None, BTreeMap::new()),
            };
            println!("TRIAL back, asked again: {:?}", off[0]);
        }
        if off.iter().all(Result::is_ok) {
            break;
        }
'''
assert s.count(A)==1
open(P,'w').write(s.replace(A,B))
