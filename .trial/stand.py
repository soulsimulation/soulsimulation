# trial only: the walk check says for the things named in STAND where each place is taken from, and the main ground
p='v2/tools/walk-gate/src/lib.rs'; s=open(p).read()
a='    // Moving slots are taken at their boarding stops'; assert s.count(a)==1
s=s.replace(a,'''    eprintln!("STAND entry {entry:?} main ground {:?}", town.main_ground());
    let asked = std::env::var("STAND").unwrap_or_default();
    for p in &places {
        let Some((what, ..)) = things.get(&p.thing) else {
            continue;
        };
        if asked != "*" && !asked.split(',').any(|k| !k.is_empty() && what.ends_with(k)) {
            continue;
        }
        let d = p.facing.rotate(replica::pose::Vec3::new(p.place.stand[0], 0, p.place.stand[1]));
        let at = d.map(|d| (p.point.x + d.x, p.point.z + d.z));
        eprintln!(
            "STAND {what} slot {} seat at {:?} taken from {at:?} none_can {}",
            p.place.slot,
            p.point,
            classes.none_can(p.thing, p.place.slot)
        );
    }
'''+a); open(p,'w').write(s)
