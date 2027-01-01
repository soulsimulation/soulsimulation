//! #11249, served: what floats lies on the water wherever a creator puts it down, and nobody who places it works that out.
//! In a world with a pond dug into its ground, a boat of the library and a boat whose kind the creator defined are placed
//! at the height of the ground there, the pond's bed: they lie on the water. A stool stays on the bed. By the bank,
//! where the water is a hand deep, a boat lies on the bed. Moved from the water to the land and back, also by a distance
//! that keeps its height over the ground, it lies on the ground and on the water again; taken back, it is exactly where
//! it was. A height a creator gives on purpose stays as given, and so does one that a file brings in as it stood.
use super::*;
use sim::ground::scene::{F_PLACE_OF, F_WATER_LEVEL};
use std::collections::BTreeSet;

/// The pond's edges, least and most x and z, m; how far from them it is shallow, m; how deep its bed is, mm.
const POND: [i32; 4] = [8, 48, -125, -80];
const SHALLOW: i32 = 4;
const BED: i64 = -1_000;
const BANK: i64 = -250;
/// The water's level, mm: it stands 800 mm over the bed and 50 mm over the shallow bank.
const LEVEL: i64 = -200;

/// A terrain tile's side, m.
const SIDE: i32 = 64;

/// How high the ground is at a whole metre, mm.
fn ground_at([x, z]: [i32; 2]) -> i64 {
    let [a, b, c, d] = POND;
    let into = [x - a, b - x, z - c, d - z].into_iter().min().unwrap();
    match into {
        ..0 => 0,
        n if n <= SHALLOW => BANK,
        _ => BED,
    }
}

/// A creator's own boat, known as one by its look alone.
const SKIFF: &str = r#"{"format":"souls-entry/1","kind":"garden:skiff","owner":"thing",
  "geometry":{"bounds_mm":[1400,600,3000]},
  "looks":{"shape":{"shapes":[{"g":"box","s":[1400,600,3000],"p":[0,300,0],"c":"body"}],
    "palette":{"body":"wood"},"tags":["boat"]}}}"#;

struct Pond {
    w: Seeded,
    socket: PathBuf,
    author: (Id, Actor),
    next: std::cell::Cell<u64>,
}

/// The test world with a pond in its ground.
fn dug(tag: &str) -> Pond {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for f in [
        "body/humanoid.json",
        "vehicles/rowing_boat.json",
        "seating/stool.json",
        "scenery/lilypad.json",
        "scenery/koi.json",
    ] {
        let name = Path::new(f).file_name().unwrap();
        std::fs::copy(root.join(f), entries.join(name)).expect("a shipped entry");
    }
    let classes = b64(&vec![0_u8; (SIDE * SIDE) as usize]);
    let tile = |tx: i32, tz: i32| {
        let mut heights = Vec::new();
        for j in 0..=SIDE {
            for i in 0..=SIDE {
                let h = ground_at([tx * SIDE + i, tz * SIDE + j]);
                heights.extend_from_slice(&i32::try_from(h).unwrap().to_le_bytes());
            }
        }
        format!(
            r#"{{"tx":{tx},"tz":{tz},"heights":"{}","classes":"{classes}"}}"#,
            b64(&heights)
        )
    };
    let tiles: Vec<String> = (-2..2)
        .flat_map(|x| (-3..2).map(move |z| (x, z)))
        .map(|(x, z)| tile(x, z))
        .collect();
    let ground = format!(r#"{{"tileM":{SIDE},"tiles":[{}]}}"#, tiles.join(","));
    let [a, b, c, e] = POND.map(|v| v * 1_000);
    let water = format!(
        r#"{{"id":"pond.water","of":"water","kind":"pond","name":"pond","level":{LEVEL},
            "polygon":[[{a},{c}],[{b},{c}],[{b},{e}],[{a},{e}]]}}"#
    );
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    top.retain(|(k, _)| k != "ground");
    top.push(("ground".into(), json::parse(&ground).unwrap()));
    let places = top.iter_mut().find(|(k, _)| k == "places");
    let Some((_, json::Value::Arr(places))) = places else {
        panic!("places")
    };
    places.push(json::parse(&water).unwrap());
    let w = seed_entries(&d, &f.to_json(), 1, (0, -100), Some(&entries));
    let author = creator(0xca);
    static_creator(&w, author.0);
    Pond {
        socket: d.join("s"),
        w,
        author,
        next: std::cell::Cell::new(1),
    }
}

impl Pond {
    fn seq(&self) -> u64 {
        let n = self.next.get();
        self.next.set(n + 20);
        n
    }

    fn edit(&self, ops: &[Op]) {
        let first = self.seq();
        let got = member_bay::try_edit_from(&self.w, &self.socket, self.author, first, ops, true);
        assert_eq!(got.kind, 1, "{got:?}");
        pass(&self.w, Duration::from_millis(200));
    }

    /// The same, as an import sends it: these things as they stood, none of them here yet.
    fn bring_in(&self, ops: &[Op]) {
        use replica::edit::Stood;
        use replica::edit::wire::with_stood;
        let mut maker = connect_socket(&self.socket);
        maker
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let (first, mut planned) = (self.seq(), 0);
        for sequence in first..first + 20 {
            let intent = Intent {
                actor: self.author.1,
                verb: Name::new(VERB).unwrap(),
                target: None,
                parameters: with_stood(parameters(ops), Some(&Stood::default())),
                sequence,
                basis: basis(self.w.root.scope(), planned),
                expiry: i64::MAX,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            };
            let bytes = encode(&intent.to_value()).unwrap();
            let long = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            maker.write_all(&long).unwrap();
            maker.write_all(&bytes).unwrap();
            let clock = clock_of(&self.w.dir);
            clock_sent(&maker, clock.as_ref(), self.author.0, sequence);
            let got = socket_end(&mut maker);
            if got.reason == "edit.stale" || got.reason == "edit.body-stale" {
                planned = got.version;
                continue;
            }
            assert_eq!(got.kind, 1, "{got:?}");
            pass(&self.w, Duration::from_millis(200));
            return;
        }
        panic!("the world went on at each")
    }

    /// A spot on the ground, mm, `y` as the creator gives it.
    fn spot(&self, [x, y, z]: [i64; 3]) -> Spot {
        Spot {
            slot: None,
            position: v3(x * 1_000, y * 1_000, z * 1_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: self.w.ground,
                height: 0,
            },
        }
    }

    fn placing(&self, kind: &str, at: [i64; 3]) -> Op {
        Op::Place {
            name: 1,
            kind: Name::new(kind).unwrap(),
            parent: Ref::Node(self.w.ground),
            at: self.spot(at),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }
    }

    /// Every thing on the ground.
    fn things(&self) -> BTreeSet<Id> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let on = t.children(t.handle(self.w.ground).unwrap()).unwrap();
        on.iter()
            .filter_map(|&h| t.node(h))
            .map(|n| n.id())
            .collect()
    }

    /// The pond, as the place it is on the ground.
    fn pond(&self) -> Id {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let on = t.children(t.handle(self.w.ground).unwrap()).unwrap();
        let water = Value::Text(Name::new("eden:water").unwrap());
        on.iter()
            .filter_map(|&h| t.node(h))
            .find(|n| n.fields().get(&F_PLACE_OF) == Some(&water))
            .expect("the pond")
            .id()
    }

    /// Puts down one of `kind` with these operations, and gives its id.
    fn put(&self, ops: &[Op]) -> Id {
        self.new_after(|| self.edit(ops))
    }

    /// The one thing that is on the ground after `done` and was not before.
    fn new_after(&self, done: impl FnOnce()) -> Id {
        let before = self.things();
        done();
        let new: Vec<Id> = self.things().difference(&before).copied().collect();
        assert_eq!(new.len(), 1, "one thing more on the ground");
        new[0]
    }

    /// Where the world has it, µm.
    fn at(&self, thing: Id) -> Vec3 {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        t.node(t.handle(thing).unwrap())
            .unwrap()
            .place()
            .unwrap()
            .position
    }

    fn moved(&self, thing: Id, to: [i64; 3]) {
        self.edit(&[Op::Move {
            node: Ref::Node(thing),
            at: self.spot(to),
        }]);
    }

    fn undo(&self) {
        let got = member_bay::undo_from(&self.w, &self.socket, self.author, self.seq());
        assert_eq!(got.kind, 1, "taken back: {got:?}");
        pass(&self.w, Duration::from_millis(200));
    }
}

#[test]
fn i11249_what_floats_lies_on_the_water_wherever_a_creator_puts_it_down() {
    use replica::kinds::defined;
    let y = dug("afloat");
    let s = serve_clocked(&y.w, &y.socket);
    s.line("listening ", 120);
    pass(&y.w, Duration::from_millis(200));
    let (_, rules) = served_copy(&y.w);
    let full = |kind: &str| {
        let is = |k: &&String| replica::world_model::plain(k) == kind;
        rules.kinds.keys().find(is).expect("pinned").clone()
    };
    let (boat, stool) = (full("eden:rowing_boat"), full("eden:stool"));
    let up = |thing: Id| y.at(thing).y;
    let mm = |v: i64| v * 1_000;

    // On the pond, at the height of its bed: the library's boat, and the creator's own, defined by the same edit.
    let rowing = y.put(&[y.placing(&boat, [20_000, BED, -110_000])]);
    assert_eq!(up(rowing), mm(LEVEL), "the library's boat is on the water");
    let skiff = defined::read(SKIFF.as_bytes(), &|_| false).unwrap().full;
    let define = Op::Place {
        name: 2,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(y.w.root),
        at: Spot {
            support: Support::None,
            ..y.spot([0; 3])
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(SKIFF.as_bytes().to_vec()))]),
    };
    let own = y.put(&[define, y.placing(&skiff, [30_000, BED, -110_000])]);
    assert_eq!(up(own), mm(LEVEL), "the creator's own boat is on the water");
    let own = y.put(&[y.placing(&skiff, [36_000, BED, -110_000])]);
    assert_eq!(up(own), mm(LEVEL), "and the next one of its kind");
    let sunk = y.put(&[y.placing(&stool, [20_000, BED, -100_000])]);
    assert_eq!(up(sunk), mm(BED), "a stool does not float");

    // By the bank the water is 50 mm deep: too little to float a boat.
    let beached = y.put(&[y.placing(&boat, [10_000, BANK, -100_000])]);
    assert_eq!(up(beached), mm(BANK), "on the bed by the bank");

    // A file's boat that lies on the bed comes in as it stood: a second import finds it by that place.
    let filed = [y.placing(&boat, [36_000, BED, -100_000])];
    let filed = y.new_after(|| y.bring_in(&filed));
    assert_eq!(up(filed), mm(BED), "as its file says");

    // From the water to the land and back, at the height of the ground.
    y.moved(rowing, [-20_000, 0, -110_000]);
    assert_eq!(up(rowing), 0, "on dry land");
    y.moved(rowing, [20_000, BED, -110_000]);
    assert_eq!(up(rowing), mm(LEVEL), "on the water again");
    let was = y.at(rowing);
    // By a distance: as high over the ground as it was, which over dry land is 800 mm in the air.
    y.moved(rowing, [-20_000, LEVEL - BED, -110_000]);
    assert_eq!(up(rowing), 0, "on dry land, not over it");
    y.undo();
    assert_eq!(y.at(rowing), was, "taken back: exactly where it was");
    y.moved(rowing, [24_000, LEVEL, -110_000]);
    assert_eq!(up(rowing), mm(LEVEL), "along the water");

    // On purpose: a wreck that sticks out of the bed, and a boat that hangs over the water.
    let wreck = y.put(&[y.placing(&boat, [20_000, BED + 300, -90_000])]);
    assert_eq!(up(wreck), mm(BED + 300), "a wreck stays as it was given");
    let was = y.at(wreck);
    y.moved(wreck, [30_000, BED + 150, -90_000]);
    assert_eq!(
        up(wreck),
        mm(BED + 150),
        "and where it is moved to on purpose"
    );
    y.undo();
    assert_eq!(y.at(wreck), was, "taken back: exactly as it was given");
    let hung = y.put(&[y.placing(&boat, [40_000, 2_000, -90_000])]);
    assert_eq!(
        up(hung),
        mm(2_000),
        "one that hangs over the water stays there"
    );

    // The water sinks under it by 300 mm: it stays where it is, and by a distance it hangs as far over the land.
    let was = y.at(rowing);
    let pond = y.pond();
    let level = Value::Nint(u64::try_from(-1 - (LEVEL - 300)).unwrap());
    y.edit(&[Op::Set {
        node: Ref::Node(pond),
        field: F_WATER_LEVEL,
        to: level,
    }]);
    assert_eq!(y.at(rowing), was, "the water's level moves no boat");
    y.moved(rowing, [-20_000, LEVEL - BED, -110_000]);
    assert_eq!(
        up(rowing),
        mm(300),
        "300 mm over the land, as over the water"
    );
    y.undo();
    y.undo();
    assert_eq!(y.at(rowing), was, "both taken back");
    // The pond is taken away: the boat stays over the dry bed, and by a distance as far over the land. Not mended here.
    y.edit(&[Op::Remove {
        node: Ref::Node(pond),
    }]);
    assert_eq!(y.at(rowing), was, "nor does taking the water away");
    y.moved(rowing, [-20_000, LEVEL - BED, -110_000]);
    assert_eq!(up(rowing), mm(LEVEL - BED), "as far over the land");
}

/// #12300: what belongs in a water by its entry lies so far under its surface, each of a row by itself, and goes with the
/// water.
#[test]
fn i12300_what_belongs_in_a_water_lies_in_it_and_goes_with_it() {
    let y = dug("in-water");
    let s = serve_clocked(&y.w, &y.socket);
    s.line("listening ", 120);
    pass(&y.w, Duration::from_millis(200));
    let (_, rules) = served_copy(&y.w);
    let full = |kind: &str| {
        let is = |k: &&String| replica::world_model::plain(k) == kind;
        rules.kinds.keys().find(is).expect("pinned").clone()
    };
    let (lily, koi) = (full("eden:lilypad"), full("eden:koi"));
    let up = |thing: Id| y.at(thing).y / 1_000;

    // A row of them in one edit, at the height of the ground under each.
    let before = y.things();
    let row: Vec<Op> = (0..3)
        .map(|k| match y.placing(&lily, [20_000 + k * 3_000, BED, -110_000]) {
            Op::Place {
                kind,
                parent,
                at,
                audience,
                fields,
                ..
            } => Op::Place {
                name: u64::try_from(k).unwrap() + 1,
                kind,
                parent,
                at,
                audience,
                fields,
            },
            _ => unreachable!("a place"),
        })
        .collect();
    y.edit(&row);
    let row: Vec<Id> = y.things().difference(&before).copied().collect();
    let all = |want: i64, why: &str| {
        let got: Vec<i64> = row.iter().map(|l| up(*l)).collect();
        assert_eq!(got, [want; 3], "{why}");
    };
    all(LEVEL, "the row is on the water");
    let fish = y.put(&[y.placing(&koi, [20_000, BED, -100_000])]);
    assert_eq!(up(fish), LEVEL - 140, "a koi is under the surface");
    // By the bank, 50 mm deep: a lily is on the surface there too, a koi on the bed and not in it.
    let near = y.put(&[y.placing(&lily, [10_000, BANK, -100_000])]);
    assert_eq!(up(near), LEVEL, "a lily in the shallows");
    let shallow = y.put(&[y.placing(&koi, [10_000, BANK, -105_000])]);
    assert_eq!(up(shallow), BANK, "a koi in the shallows");
    // On dry land it stands, and moved it lies in the water; one held up on purpose stays so.
    let dry = y.put(&[y.placing(&lily, [-20_000, 0, -110_000])]);
    assert_eq!(up(dry), 0, "on dry land");
    y.moved(dry, [30_000, BED, -95_000]);
    assert_eq!(up(dry), LEVEL, "moved into the pond");
    let held = y.put(&[y.placing(&lily, [40_000, 1_000, -95_000])]);
    assert_eq!(up(held), 1_000, "held over the water");

    // The water sinks by 300 mm, and all that lie in it with it; taken back, they are where they were.
    let pond = y.pond();
    let to = Value::Nint(u64::try_from(-1 - (LEVEL - 300)).unwrap());
    y.edit(&[Op::Set {
        node: Ref::Node(pond),
        field: F_WATER_LEVEL,
        to,
    }]);
    all(LEVEL - 300, "the row sinks with the water");
    assert_eq!(up(fish), LEVEL - 440, "and the koi");
    assert_eq!(up(near), BANK, "the bank is dry now");
    assert_eq!(up(held), 1_000, "what is held up stays");
    y.undo();
    all(LEVEL, "taken back");
    assert_eq!(up(near), LEVEL, "and by the bank");
    // The water is taken away: they lie on its dry bed, and one undo brings back both.
    y.edit(&[Op::Remove {
        node: Ref::Node(pond),
    }]);
    all(BED, "on the dry bed");
    assert_eq!(up(fish), BED, "and the koi");
    y.undo();
    all(LEVEL, "on the water again");

    // The pond is filled in: no water, and its bed raised to the land about it, by an edit that lifts each thing with the
    // ground, as a client sends it. They lie on the new ground.
    let (copy, _) = served_copy(&y.w);
    let t = copy.tree();
    let n = t.node(t.handle(y.w.ground).unwrap()).unwrap();
    let tiles = n.fields()[&sim::ground::scene::F_TILES].clone();
    let flat = |v: &Value| match v {
        Value::Array(row) => Value::Array(
            row.iter()
                .map(|cell| match cell {
                    Value::Bytes(b) if b.len() > usize::try_from(SIDE * SIDE).unwrap() => {
                        Value::Bytes(vec![0; b.len()])
                    }
                    other => other.clone(),
                })
                .collect(),
        ),
        other => other.clone(),
    };
    let Value::Array(rows) = tiles else {
        panic!("tiles")
    };
    let mut ops = vec![
        Op::Remove {
            node: Ref::Node(pond),
        },
        Op::Set {
            node: Ref::Node(y.w.ground),
            field: sim::ground::scene::F_TILES,
            to: Value::Array(rows.iter().map(flat).collect()),
        },
    ];
    for &thing in row.iter().chain([&fish, &near, &shallow, &dry, &held]) {
        let p = y.at(thing);
        let rise = -ground_at([p.x, p.z].map(|v| i32::try_from(v / 1_000_000).unwrap()));
        ops.push(Op::Move {
            node: Ref::Node(thing),
            at: y.spot([p.x / 1_000, p.y / 1_000 + rise, p.z / 1_000]),
        });
    }
    y.edit(&ops);
    all(0, "on the ground that fills the pond");
    for thing in [fish, near, shallow, dry] {
        assert_eq!(up(thing), 0, "each on the new ground");
    }
    assert_eq!(up(held), 1_000 - BED, "what is held up, as far over the ground");
    y.undo();
    all(LEVEL, "the pond is back, and they are on it");
}
