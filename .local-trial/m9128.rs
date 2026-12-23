
#[test]
#[ignore]
fn diag() {
    let mut site = Site::built(ROW.1);
    for size in [Size::Standard, Size::Medium, Size::Large] {
        let t = &mut site.town;
        t.prepare_classes([size]).expect("the size's ground");
        let view = t.view_for_size(size).expect("the size's view");
        let named: BTreeMap<Id, &String> = site.nodes.iter().map(|(n, id)| (*id, n)).collect();
        let bs = view.buildings();
        let of = |f: Id| bs.iter().find(|b| b.floors.contains_key(&f)).and_then(|b| named.get(&b.thing)).map_or("ground".to_owned(), |n| (*n).clone());
        for b in bs.iter() {
            let Some(n) = named.get(&b.thing) else { continue };
            for (_, (_, p)) in &b.floors {
                println!("DIAG {size:?} floor of {n}: {} pieces {:?}", p.pieces.len(), p.pieces.iter().map(|q| q.vertices.iter().map(|v| [v[0], v[2]]).collect::<Vec<_>>()).collect::<Vec<_>>());
            }
            for l in &b.links {
                let ends: Vec<_> = l.ends.iter().flatten().map(|e| (of(e.floor), [e.a.x / 1000, e.a.z / 1000], [e.b.x / 1000, e.b.z / 1000])).collect();
                println!("DIAG {size:?} {:?} of {n}: {} kept {:?} width {} narrow {} ends {ends:?}", l.kind, told(l), l.kept, l.width, too_narrow(l.width, size.radius_mm()));
            }
            if let Some(r) = &b.room {
                println!("DIAG {size:?} room of {n}: radius {} joins {:?}", r.radius, r.joins);
            }
        }
    }
}
