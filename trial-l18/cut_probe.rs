//! Probe (not for main): why the doors of a building of a small world are shut. CUT=<facts>; prints each link.
mod common;
use sim::walk::World as _;

#[test]
fn cut_probe() {
    for path in std::env::var("CUT").expect("CUT").split(',') {
        let text = std::fs::read_to_string(path).unwrap();
        let im = match import_eden::load(&text) { Ok(i) => i, Err(e) => { println!("CUT {path}: {e:?}"); continue; } };
        let names: std::collections::BTreeMap<_, _> = im.nodes.iter().map(|(k, v)| (*v, k.clone())).collect();
        let (t, _) = common::town_of(im, b"souls/cut-probe/1");
        for b in &t.buildings {
            let name = names.get(&b.thing).cloned().unwrap_or_default();
            for l in &b.links {
                let ends: Vec<String> = l.ends.iter().flatten().map(|e| { let m = e.middle(); format!("{}({:.2},{:.2},{:.2})", names.get(&e.floor).cloned().unwrap_or_default(), m.x as f64 / 1e6, m.y as f64 / 1e6, m.z as f64 / 1e6) }).collect();
                println!("CUT {} | {name} | {:?} | blocked {:?} | {}", path.rsplit('/').next().unwrap(), l.kind, l.blocked, ends.join(" -> "));
            }
        }
    }
}
