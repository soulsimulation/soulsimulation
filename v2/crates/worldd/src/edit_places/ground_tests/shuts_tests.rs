//! #11342: what an edit is said to shut off is what two starts would tell apart, one on the ground before it and one on
//! the ground after it: random edits of the test world (its building of two floors, its hall, its open square) with the
//! library's things all over it, planks set in doorways, on stairs, before things and anywhere, things moved and taken
//! away. A start judges everything; the edit's own answer looks only at what is near what it changes.

use super::super::Projection;
use super::filed_tests::Field;
use super::*;
use crate::no_reach::NoReach;
use replica::encode::Name;
use replica::kinds::defined;
use sim::edit::safety::{Guard, Known, guard_on};

/// How wide each plank is, mm; all are 200 mm deep and 2.2 m high.
const PLANKS: [i64; 4] = [400, 1_000, 1_800, 4_000];

/// The library's things up to 2.5 m with a place for a body, or a form that walks to a point of its own.
fn used_by_bodies() -> Vec<(String, Json)> {
    let mut found = Vec::new();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    entries_in(std::path::Path::new(root), &mut found);
    let body = |(_, s): &(String, Json)| s.get("admits").and_then(Json::str) == Some("body");
    let used = |e: &Json| {
        let slots = e.get("slots").and_then(Json::obj);
        slots.is_some_and(|s| s.iter().any(body)) || !crate::no_reach::walk_points(e).is_empty()
    };
    let small = |e: &Json| filed_tests::size(e).iter().all(|v| *v <= 2_500);
    let of = found.into_iter().map(|(k, _, v)| (k, v));
    of.filter(|(_, e)| used(e) && small(e)).collect()
}

/// The seeds of the edits, unless `SHUTS_SEED` names another: the first stands a thing on the world's entry and edits
/// on, the second sets a plank between a seat and where one stands for it.
const SEEDS: [u64; 2] = [5, 7];

fn plank(wide: i64) -> (String, Json) {
    let kind = format!("eden:plank_{wide}");
    let text = format!(r#"{{"kind":"{kind}","geometry":{{"bounds_mm":[{wide},2200,200]}}}}"#);
    (kind, json::parse(&text).unwrap())
}

/// What is shut on the ground as a start judges it: each form of a thing no body gets to, each place nobody walks to,
/// each way nobody passes and each floor no walk reaches.
#[derive(Default, Debug, PartialEq)]
struct Shut {
    forms: BTreeSet<(Id, String)>,
    places: BTreeSet<(Id, u64)>,
    links: BTreeSet<Id>,
    floors: BTreeSet<Id>,
}

/// Judged whole, on a town built whole; beside it, everything there is to judge.
fn as_a_start(w: &World) -> (Shut, Shut) {
    let mut w = w.opened_again();
    let (mut shut, mut all) = (Shut::default(), Shut::default());
    let none = NoReach::of(&mut w.town, &w.kinds);
    let tree = w.town.tree.frozen();
    let by_name: BTreeMap<&str, &Json> = w.kinds.iter().map(|(k, e)| (k.as_str(), e)).collect();
    let mut next = vec![tree.root()];
    while let Some(h) = next.pop() {
        next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        let n = tree.node(h).unwrap();
        let name = import_eden::entry_name(n.kind().as_str(), n.fields());
        let Some(entry) = by_name.get(name) else {
            continue;
        };
        for (form, ..) in crate::no_reach::walk_points(entry) {
            if none.get(n.id(), &form).is_some() {
                shut.forms.insert((n.id(), form.clone()));
            }
            all.forms.insert((n.id(), form));
        }
    }
    let view = w.town.view();
    for p in w.slots.every_place() {
        let at = (p.thing, p.place.slot);
        let walked = p.walk_end().is_ok_and(|to| {
            view.stand_near(p.floor, to, 1, None).is_some() && !view.sealed(p.floor, to)
        });
        if !walked || w.slots.no_ground(p.thing, p.place.slot) {
            shut.places.insert(at);
        }
        all.places.insert(at);
    }
    for b in w.town.buildings.clone() {
        for l in &b.links {
            if l.blocked.is_some() {
                shut.links.insert(l.id);
            }
            all.links.insert(l.id);
        }
        let view = w.town.view();
        for &floor in b.floors.keys() {
            let mut grid = (-90..=90).flat_map(|i| (-90..=90).map(move |j| (i, j)));
            let reached = grid.any(|(i, j)| {
                let at = Vec3::new(i * 250_000, 0, j * 250_000);
                let there = view.stand_near(floor, at, 1, None);
                there.is_some_and(|p| !view.sealed(floor, p))
            });
            if !reached {
                shut.floors.insert(floor);
            }
            all.floors.insert(floor);
        }
    }
    (shut, all)
}

/// Those there before and after that were open before and are shut after.
fn newly<T: Ord + Clone>(
    (before, all_before): (&BTreeSet<T>, &BTreeSet<T>),
    (after, _): (&BTreeSet<T>, &BTreeSet<T>),
) -> BTreeSet<T> {
    let shut = after.iter().filter(|t| all_before.contains(t));
    shut.filter(|t| !before.contains(t)).cloned().collect()
}

/// The words for what is shut: some whenever something is, whole with what to do next, and to whom a thing is hidden
/// neither its name nor its number.
fn words(shuts: &crate::shuts::Shuts, towns: (&Town, &Town), guard: &Guard, what: &str) {
    let to = |hidden: bool| {
        let said = crate::shuts::said(shuts, towns, guard, &|_| hidden, None);
        assert_eq!(said.is_none(), shuts.is_empty(), "{what}");
        said.map(|(_, words)| words).unwrap_or_default()
    };
    let (open, hidden) = (to(false), to(true));
    if shuts.is_empty() {
        return;
    }
    for words in [&open, &hidden] {
        assert!(
            words.starts_with("it shuts off, open until now: "),
            "{words}"
        );
        assert!(
            words.ends_with("next: put that elsewhere, or leave it"),
            "{words}"
        );
        assert!(words.len() <= 240, "{} bytes: {words}", words.len());
    }
    let things = shuts.forms.iter().map(|f| f.thing);
    for thing in things.chain(shuts.places.iter().map(|(t, _)| *t)) {
        let id = replica::world_model::show(thing);
        assert!(!hidden.contains(&id), "{id} in {hidden}");
    }
    assert!(hidden.contains("not everyone may see"), "{hidden}");
}

/// The test world, its header naming `kinds` too.
fn test_world(kinds: Vec<(String, Json)>) -> Field {
    let text = testworld::generate(1, 0).unwrap().text;
    let rows: Vec<String> = kinds
        .iter()
        .map(|(k, _)| filed_tests::kind_row(k))
        .collect();
    let with = format!("\"kinds\":[{},", rows.join(","));
    Field::of(&text.replacen("\"kinds\":[", &with, 1), kinds)
}

/// `edits` random edits from `seed`; how many forms, places, ways and floors they shut in all.
fn random_edits(seed: u64, edits: usize) -> [usize; 4] {
    let mut state = seed;
    let mut draw = move |n: i64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as i64).rem_euclid(n)
    };
    let mut kinds = used_by_bodies();
    assert!(kinds.len() > 100, "the library's: {}", kinds.len());
    kinds.extend(PLANKS.map(plank));
    let library = kinds.len() - PLANKS.len();
    let names: Vec<String> = kinds.iter().map(|(k, _)| k.clone()).collect();
    let mut f = test_world(kinds);
    let mut points = crate::shuts::Points::of(&f.w.entries);
    let entry = f.w.town.entry();
    // Where things are put: a node and how far from its middle, mm.
    let at = |f: &Field, draw: &mut dyn FnMut(i64) -> i64| {
        let (on, wide, deep) = [
            ("building/floor-0", 7_800, 5_800),
            ("building/floor-1", 7_800, 5_800),
            ("hall/floor-0", 14_800, 19_800),
            ("ground", 25_000, 25_000),
        ][draw(4) as usize];
        let spot = [draw(2 * wide) - wide, draw(2 * deep) - deep];
        (f.w.id(on), spot)
    };
    // A floor of the building lies at its height in its own frame.
    let (upstairs, roof) = (f.w.id("building/floor-1"), f.w.id("building/floor-2"));
    let set = |pose: &mut Pose, on: Id, yaw: i64| {
        let storeys = i64::from(on == upstairs) + 2 * i64::from(on == roof);
        pose.position.y = storeys * testworld::STOREY * 1_000;
        pose.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
    };
    let stood = |f: &Field, node: Id, kind: &str, on: Id, spot: [i64; 2], yaw: i64| {
        let (parent, mut change) = f.create(node, kind, on, spot);
        if let Change::Create { pose, .. } = &mut change {
            set(pose, on, yaw);
        }
        (parent, change)
    };
    let id = |n: usize| Id::new(Scope([0x7d; 16]), n as u64 + 1).unwrap();
    // The things there at the start.
    let mut there: Vec<(Id, bool)> = Vec::new();
    let mut first = Vec::new();
    for n in 0..120 {
        let kind = &names[draw(library as i64) as usize];
        let (on, spot) = at(&f, &mut draw);
        first.push(stood(&f, id(n), kind, on, spot, draw(4) * 90_000));
        there.push((id(n), false));
    }
    let mut made = there.len();
    let (part, cut) = f.part(first);
    f.commits(cut, &part);
    let mut before = as_a_start(&f.w);
    let mut shut = [0; 4];
    for edit in 0..edits {
        let mut changes = Vec::new();
        let mut taken = BTreeSet::new();
        for _ in 0..1 + draw(4) {
            match draw(8) {
                // A thing or a plank there taken away, or moved.
                what @ 0..=2 => {
                    let k = draw(there.len() as i64) as usize;
                    let (node, _) = there[k];
                    if !taken.insert(node) {
                        continue;
                    }
                    let tree = &f.w.town.tree;
                    let n = tree.node(tree.handle(node).unwrap()).unwrap();
                    let from = Frame {
                        node: n.parent().unwrap(),
                        slot: None,
                    };
                    if what == 0 {
                        there.remove(k);
                        changes.push((node, Change::Remove { node }));
                        continue;
                    }
                    // On the floor or the ground it is on: another one would be a leave and an arrival.
                    let spot = [draw(11_000) - 5_500, draw(11_000) - 5_500];
                    let mut pose = filed_tests::pose(from.node, spot);
                    set(&mut pose, from.node, draw(360) * 1_000);
                    changes.push((node, Change::Reparent { node, from, pose }));
                }
                // A new one: a plank in a way, a plank before a thing, a plank or a thing anywhere.
                what => {
                    let node = id(made);
                    made += 1;
                    let wide = PLANKS[draw(PLANKS.len() as i64) as usize];
                    let mut kind = format!("eden:plank_{wide}");
                    let (mut on, mut spot) = at(&f, &mut draw);
                    let mut yaw = draw(4) * 90_000;
                    let town = &f.w.town;
                    match what {
                        3 | 4 => {
                            let links = town.buildings.iter().flat_map(|b| &b.links);
                            let ends: Vec<_> =
                                links.flat_map(|l| l.ends.iter().flatten()).collect();
                            let end = ends[draw(ends.len() as i64) as usize];
                            let p = end.middle();
                            (on, spot) = (end.floor, [p.x / 1_000, p.z / 1_000]);
                            yaw = [0, 90_000, 33_000, 123_000][draw(4) as usize];
                        }
                        5 | 6 => {
                            let (thing, _) = there[draw(there.len() as i64) as usize];
                            let h = town.tree.handle(thing).unwrap();
                            let n = town.tree.node(h).unwrap();
                            let p = n.place().unwrap().position;
                            let by = |v: i64, d: i64| v / 1_000 + d - 1_500;
                            on = n.parent().unwrap();
                            spot = [by(p.x, draw(3_000)), by(p.z, draw(3_000))];
                        }
                        _ if draw(2) == 0 => {
                            kind = names[draw(library as i64) as usize].clone();
                        }
                        _ => {}
                    }
                    changes.push(stood(&f, node, &kind, on, spot, yaw));
                    there.push((node, true));
                }
            }
        }
        if changes.is_empty() {
            continue;
        }
        let what = format!("edit {edit} of seed {seed}: {changes:?}");
        let (part, cut) = f.part(changes);
        // Where a start on this ground takes it: an earlier edit may have stood a thing on the very place.
        f.w.town.enter_anew(entry);
        let town = &f.w.town;
        let known = Known::of(town);
        let guard = guard_on(&town.tree.frozen(), &town.doors.header, &part, &known).unwrap();
        let mut after = Projection::ground_after(town, &part, Some(&cut)).unwrap();
        after.enter_anew(entry);
        let said = crate::shuts::of(&mut f.w.town, &mut after, &guard, &f.w.entries, &mut points);
        words(&said, (&f.w.town, &after), &guard, &what);
        let forms = said.forms.iter().map(|s| (s.thing, s.form.clone()));
        let said = Shut {
            forms: forms.collect(),
            places: said.places,
            links: said.links,
            floors: said.floors,
        };
        f.commits(cut, &part);
        let now = as_a_start(&f.w);
        let ((b, all_b), (a, all_a)) = (&before, &now);
        let whole = Shut {
            forms: newly((&b.forms, &all_b.forms), (&a.forms, &all_a.forms)),
            places: newly((&b.places, &all_b.places), (&a.places, &all_a.places)),
            links: newly((&b.links, &all_b.links), (&a.links, &all_a.links)),
            floors: newly((&b.floors, &all_b.floors), (&a.floors, &all_a.floors)),
        };
        assert_eq!(said, whole, "said, and as two starts tell it: {what}");
        let counts = [
            said.forms.len(),
            said.places.len(),
            said.links.len(),
            said.floors.len(),
        ];
        println!("#11342 seed {seed} edit {edit}: {counts:?}");
        for (all, n) in shut.iter_mut().zip(counts) {
            *all += n;
        }
        before = now;
    }
    shut
}

#[test]
fn i11342_an_edit_shuts_what_two_starts_tell_apart() {
    let number = |name: &str, or: u64| {
        let v = std::env::var(name).ok();
        v.map_or(or, |v| v.parse().expect("a number"))
    };
    let edits = number("SHUTS_EDITS", 40) as usize;
    let seeds = match number("SHUTS_SEED", 0) {
        0 => SEEDS.to_vec(),
        seed => vec![seed],
    };
    for seed in seeds {
        let shut = random_edits(seed, edits);
        println!("#11342 seed {seed}: {shut:?} forms, places, ways and floors shut");
        // The first seed shuts some of each; another is asked for its answers alone.
        if seed == SEEDS[0] {
            assert!(shut.iter().all(|n| *n > 0), "of each some: {shut:?}");
        }
    }
}

/// Creators' own kinds, defined in the world, are judged by their records as the library's are by their entries: planks
/// before a board shut it, and before one whose readers stand six metres off; and a board that is moved among planks is
/// shut by its own move. What is shut already is not said again. A thing whose own slot is senselessly far off stands
/// among them all the while, and the edits are judged all the same.
#[test]
fn i11342_a_creators_own_kind_says_what_is_shut() {
    let mut f = test_world(vec![plank(4_000)]);
    let mut points = crate::shuts::Points::of(&f.w.entries);
    let entry = f.w.town.entry();
    let id = |n: u64| Id::new(Scope([0x7d; 16]), n).unwrap();
    let (root, ground) = (f.w.id("world"), f.w.id("ground"));
    let own = |f: &Field, n: u64, kind: &str, on: Id, spot: [i64; 2], fields| {
        let (_, mut change) = f.create(id(n), "eden:plank_4000", on, spot);
        if let Change::Create {
            kind: k, fields: v, ..
        } = &mut change
        {
            (*k, *v) = (Name::new(kind).unwrap(), fields);
        }
        (on, change)
    };
    // Read from `front` mm before it.
    let define = |f: &mut Field, n: u64, name: &str, front: i64| {
        let record = format!(
            r#"{{"format":"souls-entry/1","kind":"mine:{name}","owner":"thing","geometry":{{"bounds_mm":[600,1500,100]}},
            "points":{{"front":{{"role":"stand","at_mm":[0,0,{front}],"yaw_mdeg":180000}}}},"forms":{{"read":{{"who":"anyone",
            "starts":"act","needs":[],"steps":[{{"step":"walk_to","point":"front"}}],"effects":[]}}}}}}"#
        );
        let board = defined::read(record.as_bytes(), &|_| false).expect("a creator's record");
        let fields = BTreeMap::from([
            (defined::NAME, Value::Text(Name::new(&board.full).unwrap())),
            (defined::ENTRY, Value::Bytes(board.bytes)),
        ]);
        let (part, cut) = f.part(vec![own(f, n, &defined::kind().0, root, [0, 0], fields)]);
        f.commits(cut, &part);
        board.full
    };
    let (board, sign) = (
        define(&mut f, 1, "board", 700),
        define(&mut f, 2, "sign", 6_000),
    );
    let stands = [(10, &board, 0), (11, &sign, 15_000), (12, &board, -15_000)];
    let stands = stands.map(|(n, kind, x)| own(&f, n, kind, ground, [x, 0], BTreeMap::new()));
    let mut stands = Vec::from(stands);
    let row = [1, 2_000_000_000_000_000, 0, 0, 0, 1].map(replica::sky::int);
    let rows = Value::Array(vec![Value::Array(row.to_vec())]);
    let far = BTreeMap::from([(sim::ground::scene::F_SLOTS, rows)]);
    stands.push(own(&f, 13, &board, ground, [-25_000, 0], far));
    let (part, cut) = f.part(stands);
    f.commits(cut, &part);
    let mut says = |f: &mut Field, what: &str, changes: Vec<(Id, Change)>, shut: u64| {
        let (part, cut) = f.part(changes);
        f.w.town.enter_anew(entry);
        let known = Known::of(&f.w.town);
        let tree = f.w.town.tree.frozen();
        let guard = guard_on(&tree, &f.w.town.doors.header, &part, &known).unwrap();
        let mut after = Projection::ground_after(&f.w.town, &part, Some(&cut)).unwrap();
        after.enter_anew(entry);
        let entries = &f.w.entries;
        let shuts = crate::shuts::of(&mut f.w.town, &mut after, &guard, entries, &mut points);
        let form = crate::shuts::Form {
            thing: id(shut),
            form: "read".into(),
            why: crate::no_reach::NO_PLACE,
        };
        assert_eq!(shuts.forms, vec![form], "{what}");
        words(&shuts, (&f.w.town, &after), &guard, what);
        f.commits(cut, &part);
    };
    // Planks side by side, no body between them, over all the ground a walk to (x, z) may end on.
    let planks = |f: &Field, first: u64, [x, z]: [i64; 2]| -> Vec<(Id, Change)> {
        let row = |n: u64| [x, z + 400 * n as i64 - 1_400];
        (0..8)
            .map(|n| f.create(id(first + n), "eden:plank_4000", ground, row(n)))
            .collect()
    };
    let before = planks(&f, 20, [0, 700]);
    says(&mut f, "planks before a board", before, 10);
    let before = planks(&f, 30, [15_000, 6_000]);
    says(&mut f, "planks where a sign is read from", before, 11);
    let from = Frame {
        node: ground,
        slot: None,
    };
    let pose = filed_tests::pose(ground, [200, 0]);
    let node = id(12);
    let moved = vec![(node, Change::Reparent { node, from, pose })];
    says(&mut f, "a board moved among planks", moved, 12);
}

/// What stands in the middle of a flight of stairs stands in that way: the boxes at its two ends meet there (#11654).
#[test]
fn i11654_the_way_of_a_stair_is_its_whole_flight() {
    use sim::links::Kind;
    let f = test_world(vec![plank(400)]);
    let links = f.w.town.buildings.iter().flat_map(|b| &b.links);
    let mut flights = 0;
    for l in links.filter(|l| l.kind == Kind::Stairs) {
        let shuts = crate::shuts::Shuts {
            links: BTreeSet::from([l.id]),
            ..Default::default()
        };
        let ways = crate::shuts::ways(&shuts, &f.w.town);
        let [up, down] = ways.as_slice() else {
            panic!("one box at each end: {ways:?}")
        };
        // The edge of a box that is up the way, and the one beyond its end.
        let middle = |[a, b]: [[i64; 2]; 2]| [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
        let near = |s: &replica::kinds::solid::Solid| middle([s.ring[0], s.ring[3]]);
        let far = |s: &replica::kinds::solid::Solid| middle([s.ring[1], s.ring[2]]);
        let apart = |a: [i64; 2], b: [i64; 2]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs();
        assert!(apart(far(up), far(down)) > 3_000_000, "a flight: {ways:?}");
        assert!(apart(near(up), near(down)) <= 10, "they meet: {ways:?}");
        flights += 1;
    }
    assert!(flights > 0, "the building has stairs");
}
