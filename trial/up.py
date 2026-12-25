p='v2/crates/worldd/tests/edit_served/member_sheets.rs'
s=open(p).read()
a='''                "{} of {n} sheets lie; they stand at'''
assert s.count(a)==1
s=s.replace(a,'''                "LIES {:?} parent kind {:?} {} of {n} sheets lie; they stand at''')
a='''                laid.len(),
                (self.row.bodies.iter())'''
assert s.count(a)==1
s=s.replace(a,'''                self.sheets.iter().map(|x| self.row.lies(*x)).collect::<Vec<_>>(),
                self.sheets.iter().map(|x| { let (c, _) = served_copy(&self.row.w); let t = c.tree(); let p = t.node(t.handle(*x).unwrap()).unwrap().parent().unwrap(); t.node(t.handle(p).unwrap()).unwrap().kind().as_str().to_owned() }).collect::<Vec<_>>(),
'''+a)
s+='''
#[test]
fn trial_upstairs() {
    let on_floor = std::env::var("UP").unwrap() == "floor";
    let which: usize = std::env::var("WHICH").unwrap_or("0".into()).parse().unwrap();
    let mut one = floor(&format!("trial-up-{on_floor}-{which}"), 5, 0);
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let (copy, rules) = served_copy(w);
    let t = copy.tree();
    let floors = one.row.slots[..FIRST - 1].iter().zip(1..);
    let floors = floors.filter(|(s, _)| slot_kind(&s.1) == "mars:plywood_sheet");
    let floors: Vec<Id> = floors
        .map(|(_, k)| in_slot(t, one.row.row, k).unwrap())
        .flat_map(|sheet| t.children(t.handle(sheet).unwrap()).unwrap().to_vec())
        .map(|h| t.node(h).unwrap())
        .filter(|n| n.kind().as_str().starts_with(replica::kinds::ways::FLOOR))
        .map(|n| n.id())
        .collect();
    let on = floors[which];
    let x = sim::ground::scene::xform_to(t, t.handle(on).unwrap(), t.handle(w.ground).unwrap()).unwrap();
    let there = x.point(v3(0, 19_000, 0)).unwrap();
    println!("floors {floors:?} there {there:?}");
    let mut op = on_ground(w, &rules, "mars:plywood_sheet", (0, 0));
    let Op::Place { parent, at, .. } = &mut op else { unreachable!() };
    if on_floor {
        (*parent, at.position) = (Ref::Node(on), v3(0, 19_000, 0));
        at.support = Support::Surface { surface: on, height: 19_000 };
    } else {
        at.position = there;
        at.support = Support::None;
    }
    let ids = super::member_bay::edit_from(w, socket, author, 1_000_000, &[op], true);
    one.sheets = ids.values().copied().collect();
    one.from = world_tick(w);
    println!("PUT {:?}", one.row.lies(one.sheets[0]));
    pass(&one.row.w, Duration::from_secs(240));
    println!("AFTER {:?} stand {:?}", one.row.lies(one.sheets[0]), one.row.bodies.iter().map(|b| one.row.mm(*b)).collect::<Vec<_>>());
    println!("told:\\n{}", one.told().join("\\n"));
}
'''
open(p,'w').write(s)
