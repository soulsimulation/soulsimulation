//! #11540: a creator's own kind whose record has a `building` section gets its floors, rooms, windows, doorways, doors
//! and stairs when it is placed, by the code a house of the library gets them by.
use super::{W, tower};
use import_eden::F_SOLIDS;
use replica::edit::{Op, Ref};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::{building, defined};
use replica::pose::{Quat, Support, Vec3};
use replica::rules::json::{self, Value as J};
use replica::world_model::plain;
use std::collections::BTreeMap;

fn text(kind: &str) -> Vec<u8> {
    let record = tower::own(&tower::library(), kind, true);
    record.to_json().into_bytes()
}

/// How many of each kind a thing holds, at any depth.
fn holds(w: &W, thing: Id) -> BTreeMap<String, usize> {
    let tree = w.live.tree();
    let mut out = BTreeMap::new();
    let mut next = vec![tree.handle(thing).expect("the thing")];
    while let Some(h) = next.pop() {
        for c in tree.children(h).unwrap_or(&[]) {
            let kind = tree.node(*c).expect("a child").kind().clone();
            *out.entry(plain(kind.as_str()).to_owned()).or_default() += 1;
            next.push(*c);
        }
    }
    out
}

/// The floor of level `level` of `thing`.
fn storey(w: &W, thing: Id, level: u64) -> Id {
    let tree = w.live.tree();
    let of = |f: &Id| {
        let n = tree.node(tree.handle(*f).unwrap()).unwrap();
        n.fields().get(&import_eden::F_LEVEL).cloned()
    };
    let floors = w.floors(thing);
    let mut on = floors.iter().filter(|f| of(f) == Some(Value::Uint(level)));
    *on.next().expect("a floor on that level")
}

/// Every house of the library.
fn houses() -> Vec<J> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (mut next, mut out) = (vec![root], Vec::new());
    while let Some(p) = next.pop() {
        if p.is_dir() {
            next.extend(std::fs::read_dir(p).unwrap().map(|e| e.unwrap().path()));
        } else if p.extension().is_some_and(|x| x == "json")
            && let Ok(e) = json::parse(&std::fs::read_to_string(&p).unwrap())
            && e.get("building").is_some()
        {
            out.push(e);
        }
    }
    assert!(out.len() > 15, "{}", out.len());
    out
}

#[test]
fn i11540_a_house_a_creator_says_has_the_parts_of_the_librarys() {
    let parts = import_eden::placed::Parts {
        floor: "eden:floor",
        room: "eden:room",
        window: Some("eden:window"),
        door: Some("eden:door"),
    };
    // Each part as it is placed or linked, but for what the library alone says: its name after its def, and how the leaf
    // of a door is drawn and framed.
    let made = |entry: &J| {
        let (mut fields, mut next) = (BTreeMap::new(), 2);
        let (at, out) = (Ref::New(1), Ref::New(0));
        let ops = import_eden::placed::ops(entry, at, out, &mut fields, &parts, &mut next);
        let mut ops = ops.expect("its parts");
        for op in &mut ops {
            if let Op::Place { fields, .. } = op {
                fields.remove(&import_eden::F_ORIGIN);
                if fields.remove(&import_eden::F_OPEN).is_some() {
                    for f in [import_eden::F_DEF, import_eden::F_PARAMS, F_SOLIDS] {
                        fields.remove(&f);
                    }
                }
            }
        }
        (ops, fields)
    };
    for library in houses() {
        let name = library.get("kind").and_then(J::str).unwrap().to_owned();
        let mut own = tower::own(&library, "mine:house", true);
        // The gallery of the lighthouse reaches past its bounds; a creator's says how large it is.
        if name == "eden:lighthouse" {
            let bounds = json::parse("[8000,17000,8000]").unwrap();
            let geometry = tower::with(own.get("geometry").unwrap(), "bounds_mm", bounds);
            own = tower::with(&own, "geometry", geometry);
        }
        let own = defined::read_new(own.to_json().as_bytes(), &|_| false)
            .unwrap_or_else(|(n, why)| panic!("{name}: {n}: {why}"));
        let ((theirs, whole), (mine, fields)) = (made(&library), made(&own.entry));
        assert_eq!(
            theirs, mine,
            "{name}: the same floors, rooms, doors and stairs"
        );
        assert_eq!(
            building::parts(&own.entry),
            mine.len(),
            "{name}: each counted"
        );
        let kept = import_eden::placed::ids_most(&own.entry).unwrap();
        assert!(
            kept as usize >= mine.len(),
            "{name}: an id for each: {kept}"
        );
        // The page draws a thing with a def by the library's look: a creator's has its own.
        assert!(whole.contains_key(&import_eden::F_DEF));
        assert!(fields.is_empty(), "{name}: {fields:?}");
        let boxes = defined::solids_of(&own.entry).expect("its walls");
        let (Value::Array(boxes), Some(Value::Array(walls))) = (boxes, whole.get(&F_SOLIDS)) else {
            panic!("{name}: walls")
        };
        assert_eq!(boxes.len(), walls.len(), "{name}: the same walls");
    }
}

#[test]
fn i11540_it_is_placed_in_the_batch_that_defines_it_and_every_storey_holds_a_soul() {
    let mut w = W::new();
    // Its door half as large again.
    let record = tower::own(&tower::library(), "mine:tower", true);
    let record = row(&record, "doors", 0, r#"{"scale":1500}"#);
    let (mut define, kind) = w.define(1, record.to_json().as_bytes());
    // Sent without its full name, as a definition may be.
    if let Op::Place { fields, .. } = &mut define {
        fields.remove(&defined::NAME);
    }
    let mut turned = w.place(2, &kind, 12_000_000);
    if let Op::Place { at, .. } = &mut turned {
        at.orientation = Quat::from_yaw_mdeg(37_000).expect("a turn");
    }
    let (names, reserved) = w.edit(vec![define, turned]);
    let thing = names[&2];
    let has = holds(&w, thing);
    println!("{has:?}, {reserved} ids kept for its parts");
    assert_eq!((has["eden:floor"], has["eden:room"]), (3, 3), "{has:?}");
    assert_eq!(has.get("eden:door"), Some(&1), "{has:?}");
    let links = 3;
    assert!(
        reserved as usize >= has.values().sum::<usize>() + links,
        "an id kept for each: {reserved}"
    );
    let tree = w.live.tree();
    let children = tree.children(tree.handle(thing).unwrap()).unwrap();
    let door = children.iter().map(|c| tree.node(*c).unwrap());
    let mut door = door.filter(|n| plain(n.kind().as_str()) == "eden:door");
    let scale = door.next().unwrap().fields().get(&import_eden::F_SCALE);
    assert_eq!(scale, Some(&Value::Uint(1_500_000)));
    for (level, y) in [(0, 100_000), (1, 3_100_000), (2, 6_100_000)] {
        let floor = storey(&w, thing, level);
        let stood = w.stand_on(floor, Vec3::new(0, 0, 0)).expect("a Soul");
        assert_eq!(stood.position.y, y, "on level {level}: {stood:?}");
        let on = Support::Surface {
            surface: floor,
            height: 0,
        };
        assert_eq!(stood.support, on);
    }
    // Another, from the definition the world holds now.
    let (names, again) = w.edit(vec![w.place(1, &kind, -12_000_000)]);
    assert_eq!(again, reserved);
    assert_eq!(holds(&w, names[&1]), has);
    // While one stands, what it is stays.
    let tree = w.live.tree();
    let (kept, ..) = defined::nodes(tree)
        .into_iter()
        .find(|n| n.1 == kind)
        .expect("the kind");
    let e = replica::edit::Edit {
        claim: None,
        intent: w.intents.mint().expect("an id"),
        actor: replica::effects::Actor::Creator(w.world.creator),
        planned: w.live.version(),
        ops: vec![Op::Remove {
            node: Ref::Node(kept),
        }],
    };
    let no = replica::edit::check(e, &w.live.frozen(), &w.world).expect_err("in use");
    assert_eq!(no.name, "kind.in-use");
}

#[test]
fn i11540_drawn_at_another_size_it_is_refused_and_says_what_to_do() {
    let mut w = W::new();
    let (define, kind) = w.define(1, &text("mine:tower"));
    w.edit(vec![define]);
    let mut op = w.place(1, &kind, 12_000_000);
    if let Op::Place { fields, .. } = &mut op {
        fields.insert(import_eden::F_SCALE, Value::Uint(2_000_000));
    }
    let mut e = replica::edit::Edit {
        claim: None,
        intent: w.intents.mint().expect("an id"),
        actor: replica::effects::Actor::Creator(w.world.creator),
        planned: w.live.version(),
        ops: vec![op],
    };
    let none = json::parse("{}").expect("no boot entries");
    let kinds = w.world.kinds.clone();
    let no = worldd::buildsafe::with_buildings(&mut e, &none, &kinds, w.live.tree());
    let no = no.expect_err("refused");
    assert_eq!(no.name, "edit.building-plan");
    assert!(no.detail.contains("at the size you want"), "{}", no.detail);
}

/// The tower's record after `change`, as it is taken.
fn sent(change: impl FnOnce(J) -> J) -> Result<(), (&'static str, String)> {
    let record = change(tower::own(&tower::library(), "mine:tower", true));
    defined::read_new(record.to_json().as_bytes(), &|_| false).map(|_| ())
}

/// `record` with its section `section` after `change`.
fn within(record: &J, section: &str, change: impl FnOnce(&J) -> J) -> J {
    let changed = change(record.get(section).expect(section));
    tower::with(record, section, changed)
}

/// `record` with the words `said` in row `k` of its building's `list`.
fn row(record: &J, list: &str, k: usize, said: &str) -> J {
    let J::Obj(said) = json::parse(said).expect("JSON") else {
        panic!("words")
    };
    within(record, "building", |b| {
        let mut rows = tower::rows(b, list).to_vec();
        for (key, v) in said {
            rows[k] = tower::with(&rows[k], &key, v);
        }
        tower::with(b, list, J::Arr(rows))
    })
}

#[test]
fn i11540_a_mistake_is_refused_by_the_row_it_stands_in() {
    sent(|r| r).expect("taken as it is");
    let cases: &[(&str, usize, &str, &str)] = &[
        (
            "floors",
            0,
            r#"{"polygon":[[0,0],[1000,1000],[1000,0],[0,1000]]}"#,
            "building.floors.0.polygon crosses itself",
        ),
        (
            "floors",
            0,
            r#"{"polygon":[[0,0],[1000,0],[500,0]]}"#,
            "building.floors.0.polygon crosses itself",
        ),
        (
            "floors",
            0,
            r#"{"polygon":[[0,0],[9000,0],[0,1000]]}"#,
            "building.floors.0.polygon.1 [9000, 0] lies outside geometry.bounds_mm",
        ),
        (
            "floors",
            1,
            r#"{"y":1000}"#,
            "level 1 lies at 1000 and level 0 at 100",
        ),
        (
            "floors",
            1,
            r#"{"level":7}"#,
            "a floor on level 2 and none on level 1",
        ),
        (
            "floors",
            0,
            r#"{"level":16}"#,
            "building.floors.0.level is 16; it is a whole number from 0 to 15",
        ),
        (
            "rooms",
            1,
            r#"{"pose":[0,3000,0,0]}"#,
            "no floor on level 1 at 3000",
        ),
        (
            "rooms",
            1,
            r#"{"pose":[0,3100,0,90000]}"#,
            "building.rooms.1.pose.3 is 0",
        ),
        (
            "rooms",
            1,
            r#"{"id":"entrance"}"#,
            "building.rooms.1.id entrance is another part's already",
        ),
        ("rooms", 1, r#"{"id":"floor-1"}"#, "a name the world gives"),
        ("rooms", 1, r#"{"height":90000}"#, "its ceiling"),
        (
            "openings",
            0,
            r#"{"to":"cellar"}"#,
            "building.openings.0.to cellar",
        ),
        (
            "floors",
            1,
            r#"{"tag":"top"}"#,
            "the tag top on level 1 is the id of a room on level 2",
        ),
        (
            "openings",
            0,
            r#"{"at":[0,0]}"#,
            "is in no wall of room entrance",
        ),
        (
            "openings",
            0,
            r#"{"width":300}"#,
            "building.openings.0.width is 300",
        ),
        (
            "openings",
            0,
            r#"{"level":1,"from":"room"}"#,
            "leads into the air",
        ),
        (
            "stairs",
            0,
            r#"{"path":[[532,973],[600,1000]]}"#,
            "its last point [600, 1000] lies on",
        ),
        (
            "stairs",
            0,
            r#"{"path":[[532,973],[0,0]]}"#,
            "rises 3000 over",
        ),
        ("stairs", 0, r#"{"to":0}"#, "goes up"),
        (
            "stairs",
            0,
            r#"{"kind":"slide"}"#,
            "building.stairs.0.kind is stairs or ramp",
        ),
        (
            "doors",
            0,
            r#"{"opening":"window-1"}"#,
            "no opening of kind door",
        ),
        (
            "doors",
            0,
            r#"{"scale":9000}"#,
            "building.doors.0.scale is 9000; it is a whole number from 500 to 4000",
        ),
        (
            "doors",
            0,
            r#"{"params":"{}"}"#,
            "building.doors.0.params is nothing it says",
        ),
        (
            "doors",
            0,
            r#"{"lock":true}"#,
            "building.doors.0.lock is nothing it says",
        ),
    ];
    for (list, k, said, why) in cases {
        let (name, detail) = sent(|r| row(&r, list, *k, said)).expect_err(why);
        println!("{list} {said}: {name}: {detail}");
        assert_eq!(name, building::REFUSED, "{detail}");
        assert!(detail.contains(why), "{detail}, not {why}");
    }
    let twice = |r: J| {
        row(
            &row(&r, "floors", 0, r#"{"tag":"up"}"#),
            "floors",
            1,
            r#"{"tag":"up"}"#,
        )
    };
    let (_, why) = sent(twice).expect_err("one tag on two levels");
    assert!(
        why.contains("the tag up is on level 0 and on level 1"),
        "{why}"
    );
    // Whoever is in it would go with it.
    let taken = json::parse(r#"{"grip":{"at_mm":[0,900,0],"role":"grip"}}"#).expect("JSON");
    let (_, why) = sent(|r| tower::with(&r, "points", taken)).expect_err("a house is not carried");
    assert!(why.contains("stands where it is placed"), "{why}");
    // A wall that reaches out of the building by its corner alone.
    let long =
        json::parse("[[0,0,3500,100,45000,0,3000],[0,0,2100,2100,45000,0,3000]]").expect("JSON");
    let J::Arr(long) = long else { panic!("rows") };
    for wall in long {
        let out = |r: J| {
            within(&r, "geometry", |g| {
                tower::with(g, "solids_mm", J::Arr(vec![wall]))
            })
        };
        let (_, why) = sent(out).expect_err("a corner outside");
        assert!(why.contains("a corner of it"), "{why}");
    }
    let none = || J::Arr(vec![]);
    for list in ["slots", "solids", "def"] {
        let more = |r: J| within(&r, "building", |b| tower::with(b, list, none()));
        let (_, why) = sent(more).expect_err(list);
        assert!(
            why.contains(&format!("building.{list} is nothing")),
            "{why}"
        );
    }
    // Without walls the whole of it would be one closed box.
    for walls in [none(), J::Null] {
        let bare = |r: J| within(&r, "geometry", |g| tower::with(g, "solids_mm", walls));
        assert!(sent(bare).is_err());
    }
    // It is walked by its own floors and stairs, or by its building's.
    let both = json::parse(r#"[{"top_mm":300,"size_mm":[3000,3000]}]"#).expect("JSON");
    let both = |r: J| within(&r, "geometry", |g| tower::with(g, "floors", both));
    let (_, why) = sent(both).expect_err("two floors at one place");
    assert!(why.contains("both say how it is walked"), "{why}");
}

#[test]
fn i11540_one_record_is_bounded() {
    let times = |rows: &[J], n: usize| J::Arr(vec![rows[0].clone(); n]);
    for (list, most) in [
        ("floors", building::FLOORS_MOST),
        ("rooms", building::ROOMS_MOST),
        ("openings", building::OPENINGS_MOST),
        ("stairs", building::STAIRS_MOST),
        ("doors", building::DOORS_MOST),
    ] {
        let more = |r: J| {
            within(&r, "building", |b| {
                tower::with(b, list, times(tower::rows(b, list), most + 1))
            })
        };
        let (name, why) = sent(more).expect_err(list);
        assert_eq!(name, "kind.too-many", "{list}: {why}");
    }
    let walls = |n: usize| {
        move |r: J| {
            within(&r, "geometry", |g| {
                tower::with(g, "solids_mm", times(tower::rows(g, "solids_mm"), n))
            })
        }
    };
    sent(walls(building::SOLIDS_MOST)).expect("as many walls as a building may have");
    let (name, why) = sent(walls(building::SOLIDS_MOST + 1)).expect_err("one more");
    assert_eq!(name, "kind.too-many", "{why}");
    // As many parts as a record can say are placed in one edit.
    let most = building::LEVEL_MOST as usize
        + 1
        + building::ROOMS_MOST
        + building::OPENINGS_MOST
        + building::STAIRS_MOST
        + building::DOORS_MOST;
    assert!(
        most <= replica::edit::OPS_WITH_PARTS_MOST - replica::edit::OPS_MOST,
        "{most}"
    );
    // Sixteen floors of 100 m by 100 m: small enough each, 160,000 m² together.
    let floors = (0..16).map(|l| {
        let y = 100 + 3_000 * l;
        let text = format!(
            r#"{{"level":{l},"y":{y},"polygon":[[-50000,-50000],[50000,-50000],[50000,50000],[-50000,50000]]}}"#
        );
        json::parse(&text).expect("JSON")
    });
    let slab = r#"{"bounds_mm":[100000,60000,100000],"solids_mm":[[0,0,100,100,0,0,3000]]}"#;
    let record = tower::own(&tower::library(), "mine:slab", true);
    let record = tower::with(&record, "geometry", json::parse(slab).expect("JSON"));
    let floors = J::object([("floors", J::Arr(floors.collect()))]);
    let record = tower::with(&record, "building", floors);
    let (name, why) =
        defined::read_new(record.to_json().as_bytes(), &|_| false).expect_err("too much ground");
    assert_eq!(name, "kind.too-large", "{why}");
}

#[test]
fn i11540_a_held_record_this_version_would_refuse_stays_without_its_storeys() {
    let record = tower::own(&tower::library(), "mine:tower", true);
    let record = row(&record, "stairs", 0, r#"{"width":10}"#);
    let held = defined::read(record.to_json().as_bytes(), &|_| false).expect("still a kind");
    assert!(held.entry.get("building").is_none());
    assert!(defined::read_new(record.to_json().as_bytes(), &|_| false).is_err());
}
