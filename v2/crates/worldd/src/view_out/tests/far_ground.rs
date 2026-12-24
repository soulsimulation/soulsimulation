//! #10197: a large ground in the public stream. Its generation names the ground's sheets and holds their files; a reader
//! that asks for them has the ground as it was at each part, in an older generation too; a writer started again writes
//! the same files; and any other world's stream is what it was.

use super::*;
use replica::effects::Header;
use replica::ids::Hash;
use replica::stream::far::{Sheet, TILE_SIZE, TILES, read_square};
use replica::stream::public::{FAR_FORMAT, FORMAT};
use std::os::unix::fs::MetadataExt;

type At = (i64, i64);

/// The header of a world begun on this build: its ground is kept in blocks.
fn begun() -> Header {
    header().beginning(1).expect("a header")
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

/// A tile of 64 m in cells of 4 m, `up` mm above its hills.
fn tile((x, z): At, up: i32) -> Value {
    let y = |i: i64, j: i64| {
        let (x, z) = ((x * 16 + i) as i32, (z * 16 + j) as i32);
        (x * 37).rem_euclid(900) * 3 + (z * 53).rem_euclid(700) + up
    };
    let points = (0..17).flat_map(|j| (0..17).map(move |i| (i, j)));
    let heights = points.flat_map(|(i, j)| y(i, j).to_le_bytes()).collect();
    Value::Array(vec![
        int(x),
        int(z),
        Value::Bytes(heights),
        Value::Bytes(vec![0; 256]),
    ])
}

/// `side` by `side` tiles round the middle.
fn tiles(side: i64) -> Vec<Value> {
    let from = -(side / 2);
    let at = (from..from + side).flat_map(|z| (from..from + side).map(move |x| (x, z)));
    at.map(|at| tile(at, 0)).collect()
}

fn ground_id() -> Id {
    Id::new(Scope([72; 16]), 1).unwrap()
}

fn body_id() -> Id {
    Id::new(Scope([72; 16]), 2).unwrap()
}

/// The entry that lays the ground: under the zone, for `audience`.
fn laid(h: &Header, seq: u64, audience: Audience, rows: Vec<Value>) -> Effect {
    let mut e = w3e_create(h, seq, ground_id(), h.zone, audience);
    if let Body::Changes(cs) = &mut e.body
        && let Change::Create { fields, .. } = &mut cs[0].change
    {
        fields.insert(TILE_SIZE, Value::Uint(64_000));
        fields.insert(TILES, Value::Array(rows));
    }
    e
}

fn wrote(seq: u64, node: Id, change: Change) -> Effect {
    let rest = Rest::new();
    let body = Body::Changes(vec![ChangeRec { change, rest }]);
    w3e_effect(seq, node, Audience::Everyone, body)
}

/// Every file under `dir`, by its path from there.
fn under(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                todo.push(e.path());
            } else {
                let name = e.path().strip_prefix(dir).unwrap().to_owned();
                out.insert(
                    name.to_str().unwrap().to_owned(),
                    fs::read(e.path()).unwrap(),
                );
            }
        }
    }
    out
}

/// The ground's tiles as a reader of the generation `files` has them when its state is `state`: from the sheets the state
/// names and the squares those name, each asked for by its hash; none when the state holds no ground.
fn read(files: &BTreeMap<String, Vec<u8>>, state: &Value) -> Option<BTreeMap<At, Value>> {
    let Value::Map(m) = state else {
        panic!("a state")
    };
    let Some(Value::Array(rows)) = m.get(&2) else {
        panic!("its nodes")
    };
    let field = rows.iter().find_map(|r| {
        let Value::Array(r) = r else { return None };
        let [id, Value::Map(node)] = r.as_slice() else {
            return None;
        };
        let Some(Value::Map(fields)) = node.get(&5) else {
            return None;
        };
        (replica::effects::read_id(id).ok()? == ground_id()).then(|| fields[&TILES].clone())
    })?;
    let number = |v: &Value| match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a place"),
    };
    let file = |hash: &[u8]| &files[&format!("f/{}", replica::encode::to_hex(hash))];
    let Value::Map(field) = field else {
        panic!("a large ground's field names sheets")
    };
    let Some(Value::Array(named)) = field.get(&2) else {
        panic!("its sheets")
    };
    let mut out = BTreeMap::new();
    for s in named {
        let Value::Array(s) = s else {
            panic!("a sheet's name")
        };
        let [x, z, Value::Bytes(hash), _] = s.as_slice() else {
            panic!("[sx, sz, hash, bytes]")
        };
        let sheet = Sheet::read((number(x), number(z)), hash, file(hash)).unwrap();
        for q in &sheet.squares {
            let name = q.hash.to_bytes();
            for row in read_square(ground_id(), q.at, &name, file(&name)).unwrap() {
                let Value::Array(r) = &row else {
                    panic!("a tile")
                };
                assert!(out.insert((number(&r[0]), number(&r[1])), row).is_none());
            }
        }
    }
    Some(out)
}

/// What a run leaves: the names of its generations as they began, each one's files, and the last public hash.
#[derive(PartialEq)]
struct Ran {
    began: Vec<String>,
    gens: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    dir: PathBuf,
    hash: Vec<u8>,
}

/// One part for each of `packets`, generations of 3 parts, the writer opened again after each record of `restarts`.
fn run(tag: &str, h: &Header, first: &[Effect], packets: &[Effect], restarts: &[u64]) -> Ran {
    let d = scratch(&format!("far-{tag}"));
    let views = d.join("views");
    let store = directoryd::directory::store::Memory::default();
    let mut world = Replica::start(h.stored()).unwrap();
    for e in first {
        world.apply_bytes(&w3e_packet(h, vec![e.clone()])).unwrap();
    }
    // The world the stream begins from, as a start has it: a writer opened again reads it from its checkpoint.
    let checkpoint = w3e_checkpoint(&d.join("checkpoint"), h, &mut world, 0);
    let open = || {
        let start = PublicStart {
            names: None,
            root: &views,
            header: h,
            key: key(h),
            initial: Replica::restored(h.clone(), world.tree().frozen(), world.version()),
            record: 0,
            checkpoint: Some(checkpoint.clone()),
            text: None,
            clock_seed: None,
            history: None,
        };
        let mut w = PublicWriter::open(start, &store).unwrap();
        w.generation_parts = 3;
        w.prune_grace = Duration::from_secs(3600);
        w
    };
    let name = |b: &[u8]| replica::encode::to_hex(&replica::ids::sha256(b));
    let mut out = open();
    let mut began = vec![name(&out.baseline)];
    for (r, e) in packets.iter().enumerate() {
        out.push(r as u64, &w3e_packet(h, vec![e.clone()])).unwrap();
        out.flush().unwrap();
        let g = name(&out.baseline);
        if began.last() != Some(&g) {
            began.push(g);
        }
        if restarts.contains(&(r as u64)) {
            drop(out);
            out = open();
        }
    }
    let hash = out.player.hash().unwrap();
    drop(out);
    let dir = views.join(stream::dir(h, &key(h))).join("g");
    let gens = fs::read_dir(&dir).unwrap().flatten();
    let gens = gens
        .map(|g| (g.file_name().into_string().unwrap(), under(&g.path())))
        .collect();
    Ran {
        began,
        gens,
        dir,
        hash,
    }
}

fn format_of(baseline: &[u8]) -> Value {
    object_map(baseline).unwrap()[&1].clone()
}

/// The ground as `rows` put into it one after another leave it.
fn ground_with(rows: &[Vec<Value>], side: i64) -> BTreeMap<At, Value> {
    let mut out = BTreeMap::new();
    let number = |v: &Value| match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a place"),
    };
    for row in tiles(side)
        .into_iter()
        .chain(rows.iter().flatten().cloned())
    {
        let Value::Array(r) = &row else {
            panic!("a tile")
        };
        out.insert((number(&r[0]), number(&r[1])), row);
    }
    out
}

/// The body made, then a hill, its neighbour, a step of the body, and so on: 11 parts, five of them the ground's.
fn walk_and_dig(h: &Header) -> (Vec<Effect>, Vec<Option<Vec<Value>>>) {
    let mut packets = vec![w3e_create(h, 0, body_id(), h.zone, Audience::Everyone)];
    let mut dug = vec![None];
    for r in 1..11 {
        let at = [(0, 0), (3, 3), (15, 15), (0, 0), (-16, 5)][r as usize / 2 % 5];
        if r % 2 == 1 {
            let rows = vec![tile(at, 500 + r as i32)];
            let change = Change::Rows {
                node: ground_id(),
                field: TILES,
                rows: rows.clone(),
                len: None,
            };
            packets.push(wrote(r, ground_id(), change));
            dug.push(Some(rows));
        } else {
            packets.push(wrote(r, body_id(), set(body_id(), 40, Value::Uint(r))));
            dug.push(None);
        }
    }
    (packets, dug)
}

#[test]
fn a_large_ground_is_read_from_its_files_at_every_part_and_in_older_generations() {
    let h = begun();
    let first = [laid(&h, 0, Audience::Everyone, tiles(32))];
    let (packets, dug) = walk_and_dig(&h);
    // The writer's records go on after the ground's.
    let packets: Vec<Effect> = packets
        .into_iter()
        .map(|mut e| {
            e.envelope.sequence += 1;
            e
        })
        .collect();
    let ran = run("read", &h, &first, &packets, &[]);
    assert_eq!(ran.began.len(), 4, "a new generation every 3 parts");
    assert_eq!(ran.gens.len(), 4, "none pruned within the grace");
    let (mut part, mut rows) = (0, Vec::new());
    for g in &ran.began {
        let files = &ran.gens[g];
        let baseline = &files["baseline"];
        assert_eq!(format_of(baseline), Value::Uint(FAR_FORMAT));
        assert!(baseline.len() < 16 << 10, "{} bytes", baseline.len());
        let mut p = PublicPlayer::start(h.stored(), baseline).unwrap();
        assert!(
            read(files, p.state()).unwrap() == ground_with(&rows, 32),
            "the ground the generation begins with"
        );
        for n in 0.. {
            let Some(bytes) = files.get(&n.to_string()) else {
                break;
            };
            assert!(bytes.len() < 16 << 10, "part {part}: {} bytes", bytes.len());
            p.play(bytes).unwrap();
            rows.extend(dug[part].clone());
            assert!(
                read(files, p.state()).unwrap() == ground_with(&rows, 32),
                "the ground at part {part}"
            );
            part += 1;
        }
    }
    assert_eq!(part, 11, "every part was read");
    // A generation holds nothing that nothing in it names: the ground's 64 squares and 4 sheets, and what each hill made.
    let count = |g: &str| ran.gens[g].keys().filter(|n| n.starts_with("f/")).count();
    let changed: Vec<usize> = ran.began.iter().map(|g| count(g)).collect();
    println!("ground files in each generation: {changed:?}");
    assert!(changed.iter().all(|n| (68..68 + 3 * 5).contains(n)));
    // A file the last generation still names is on the disk once.
    let of = |g: &str| ran.dir.join(g).join("f");
    let shared = fs::read_dir(of(&ran.began[3])).unwrap().flatten();
    let shared = shared.filter(|f| {
        let before = of(&ran.began[2]).join(f.file_name());
        fs::metadata(before).is_ok_and(|b| b.ino() == f.metadata().unwrap().ino())
    });
    assert!(shared.count() >= 60, "the squares no hill touched");
    // Each file's name is its own bytes'.
    for (name, bytes) in &ran.gens[&ran.began[0]] {
        if let Some(hex) = name.strip_prefix("f/") {
            let named = |p| replica::encode::to_hex(&Hash::of(p, bytes).to_bytes()) == hex;
            use replica::ids::Purpose;
            assert!(
                named(Purpose::Sheet) || named(Purpose::StatePublic),
                "{name}"
            );
        }
    }
    // A writer opened again after every record writes the same generations, files and all.
    let every: Vec<u64> = (0..11).collect();
    let again = run("again", &h, &first, &packets, &every);
    assert_eq!(again.began, ran.began);
    assert!(again.gens == ran.gens, "a restart writes the same files");
    assert_eq!(again.hash, ran.hash);
}

#[test]
fn a_ground_that_grows_past_the_line_begins_a_generation() {
    let h = begun();
    let grown = Change::Rows {
        node: ground_id(),
        field: TILES,
        rows: (0..4).map(|k| tile((14 + k, 0), 9)).collect(),
        len: Some(28 * 28 + 4),
    };
    let hill = |seq, up| {
        let change = Change::Rows {
            node: ground_id(),
            field: TILES,
            rows: vec![tile((1, 1), up)],
            len: None,
        };
        wrote(seq, ground_id(), change)
    };
    // 28 by 28 tiles round the middle lie in 8 by 8 squares by their place: laid from -16 they are 7 by 7.
    let small: Vec<Value> = (0..28 * 28)
        .map(|k| tile((k % 28 - 16, k / 28 - 16), 0))
        .collect();
    let first = [laid(&h, 0, Audience::Everyone, small)];
    let packets = [hill(1, 5), wrote(2, ground_id(), grown), hill(3, 7)];
    let ran = run("grown", &h, &first, &packets, &[]);
    assert_eq!(ran.began.len(), 2);
    let (before, after) = (&ran.gens[&ran.began[0]], &ran.gens[&ran.began[1]]);
    assert_eq!(format_of(&before["baseline"]), Value::Uint(FORMAT));
    assert!(before.keys().all(|n| !n.starts_with("f/")));
    assert_eq!(format_of(&after["baseline"]), Value::Uint(FAR_FORMAT));
    let mut p = PublicPlayer::start(h.stored(), &after["baseline"]).unwrap();
    let at = |p: &PublicPlayer| read(after, p.state()).unwrap();
    assert_eq!(at(&p).len(), 28 * 28 + 4);
    assert!(at(&p)[&(14, 0)] == tile((14, 0), 9) && at(&p)[&(1, 1)] == tile((1, 1), 5));
    let mut n = 0;
    while let Some(part) = after.get(&n.to_string()) {
        p.play(part).unwrap();
        n += 1;
    }
    assert!(n > 0 && at(&p)[&(1, 1)] == tile((1, 1), 7));
    let again = run("grown-again", &h, &first, &packets, &[0, 1, 2]);
    assert_eq!(again.began, ran.began);
    assert!(again.gens == ran.gens, "a restart writes the same files");
}

/// A ground of 1.4 km, and a large one in a world from before blocks, are given as before, byte for byte: the baseline is
/// the whole public state in the last format, and there are no ground files.
#[test]
fn any_other_ground_is_given_as_it_was() {
    for (what, h, rows) in [
        ("small", begun(), tiles(22)),
        ("before", header(), tiles(32)),
    ] {
        let first = [laid(&h, 0, Audience::Everyone, rows)];
        let hill = Change::Rows {
            node: ground_id(),
            field: TILES,
            rows: vec![tile((1, 1), 5)],
            len: None,
        };
        let packets = [wrote(1, ground_id(), hill)];
        let ran = run(&format!("as-was-{what}"), &h, &first, &packets, &[0]);
        let mut world = Replica::start(h.stored()).unwrap();
        world.apply_bytes(&w3e_packet(&h, first.to_vec())).unwrap();
        let state = replica::stream::public::project(&h, &world.tree().to_state()).unwrap();
        let whole = Value::Map(BTreeMap::from([
            (1, Value::Uint(3)),
            (2, Value::Bytes(h.hash().to_bytes())),
            (3, state),
            (4, Value::Uint(0)),
        ]));
        let files = &ran.gens[&ran.began[0]];
        assert!(files["baseline"] == encode(&whole).unwrap(), "{what}");
        assert!(files.keys().all(|n| !n.starts_with("f/")), "{what}");
        let mut p = PublicPlayer::start(h.stored(), &files["baseline"]).unwrap();
        p.play(&files["0"]).unwrap();
        world
            .apply_bytes(&w3e_packet(&h, packets.to_vec()))
            .unwrap();
        let now = replica::stream::public::project(&h, &world.tree().to_state()).unwrap();
        assert!(
            *p.state() == now,
            "{what}: the part's state holds the tiles"
        );
    }
}

/// Only what everybody may see is ever written: a large ground kept from the public has no files, and nothing of the
/// stream names it.
#[test]
fn a_ground_that_is_not_everyones_has_no_files() {
    let h = begun();
    let first = [laid(&h, 0, Audience::Of(body_id()), tiles(32))];
    let packets = [w3e_create(&h, 1, body_id(), h.zone, Audience::Everyone)];
    let ran = run("kept", &h, &first, &packets, &[]);
    for files in ran.gens.values() {
        assert_eq!(format_of(&files["baseline"]), Value::Uint(FORMAT));
        assert!(files.keys().all(|n| !n.starts_with("f/")));
        let p = PublicPlayer::start(h.stored(), &files["baseline"]).unwrap();
        assert!(read(files, p.state()).is_none());
    }
}
