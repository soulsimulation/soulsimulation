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

/// What the public `state` holds as the ground's tiles; none when it holds no ground, or a ground without them.
fn told(state: &Value) -> Option<Value> {
    let Value::Map(m) = state else {
        panic!("a state")
    };
    let Some(Value::Array(rows)) = m.get(&2) else {
        panic!("its nodes")
    };
    rows.iter().find_map(|r| {
        let Value::Array(r) = r else { return None };
        let [id, Value::Map(node)] = r.as_slice() else {
            return None;
        };
        let Some(Value::Map(fields)) = node.get(&5) else {
            return None;
        };
        (replica::effects::read_id(id).ok()? == ground_id())
            .then(|| fields.get(&TILES).cloned())
            .flatten()
    })
}

fn number(v: &Value) -> i64 {
    match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a place"),
    }
}

/// `rows`, a ground's tiles, by their places.
fn by_place(rows: Vec<Value>) -> BTreeMap<At, Value> {
    let mut out = BTreeMap::new();
    for row in rows {
        let Value::Array(r) = &row else {
            panic!("a tile")
        };
        out.insert((number(&r[0]), number(&r[1])), row);
    }
    out
}

/// The ground's tiles as a reader of the generation `files` has them when its state is `state`: from the sheets the state
/// names and the squares those name, each asked for by its hash; none when the state holds no ground.
fn read(files: &BTreeMap<String, Vec<u8>>, state: &Value) -> Option<BTreeMap<At, Value>> {
    let file = |hash: &[u8]| {
        let name = format!("f/{}", replica::encode::to_hex(hash));
        let bytes = files.get(&name);
        bytes.unwrap_or_else(|| panic!("{name} is named and not there"))
    };
    let Value::Map(field) = told(state)? else {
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
    run_in(tag, h, first, packets, (restarts, &[]), Closed::default())
}

/// The same in a world where `closed` holds, the served folder deleted before the writer is opened after each of `lost`.
fn run_in(
    tag: &str,
    h: &Header,
    first: &[Effect],
    packets: &[Effect],
    (restarts, lost): (&[u64], &[u64]),
    closed: Closed,
) -> Ran {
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
        let mut w = PublicWriter::open_hiding(start, &store, closed.clone()).unwrap();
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
        if restarts.contains(&(r as u64)) || lost.contains(&(r as u64)) {
            drop(out);
            if lost.contains(&(r as u64)) {
                fs::remove_dir_all(&views).unwrap();
            }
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
    let rows = rows.iter().flatten().cloned();
    by_place(tiles(side).into_iter().chain(rows).collect())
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
    // So does one opened again without its served folder, in the middle of a generation: that one, and all after it.
    let without = run_in(
        "without",
        &h,
        &first,
        &packets,
        (&[], &[7]),
        Closed::default(),
    );
    assert_eq!(without.began, ran.began);
    assert_eq!(without.hash, ran.hash);
    let left: Vec<&String> = without.gens.keys().collect();
    let mut last: Vec<&String> = ran.began[2..].iter().collect();
    last.sort();
    assert_eq!(left, last, "those written since the folder was deleted");
    for (g, files) in &without.gens {
        assert!(
            *files == ran.gens[g],
            "{g} is written again, its ground too"
        );
    }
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

/// #10197: a world made before there were blocks gives its ground whole, however large; the entry that turns it begins a
/// generation that gives the ground in sheets, though that entry doesn't touch it, and a writer opened again anywhere
/// writes the same files. One turned while its ground is small goes on as it was, until the ground grows past the line.
#[test]
fn a_large_ground_of_a_turned_world_begins_a_generation() {
    let h = header();
    assert!(!h.tiles_in_blocks());
    let hill = |seq, up| {
        let change = Change::Rows {
            node: ground_id(),
            field: TILES,
            rows: vec![tile((1, 1), up)],
            len: None,
        };
        wrote(seq, ground_id(), change)
    };
    let turn = |seq| {
        let change = set(h.zone, replica::tree::F_IN_BLOCKS, replica::tree::mark());
        wrote(seq, h.zone, change)
    };
    let first = [laid(&h, 0, Audience::Everyone, tiles(32))];
    let packets = [hill(1, 5), turn(2), hill(3, 7), hill(4, 9)];
    let ran = run("turned", &h, &first, &packets, &[]);
    assert_eq!(ran.began.len(), 2);
    let (before, after) = (&ran.gens[&ran.began[0]], &ran.gens[&ran.began[1]]);
    assert_eq!(format_of(&before["baseline"]), Value::Uint(FORMAT));
    assert!(before.keys().all(|n| !n.starts_with("f/")));
    assert_eq!(format_of(&after["baseline"]), Value::Uint(FAR_FORMAT));
    let mut p = PublicPlayer::start(h.stored(), &after["baseline"]).unwrap();
    let at = |p: &PublicPlayer| read(after, p.state()).unwrap();
    assert!(at(&p) == ground_with(&[vec![tile((1, 1), 5)]], 32));
    let mut n = 0;
    while let Some(part) = after.get(&n.to_string()) {
        p.play(part).unwrap();
        n += 1;
    }
    assert!(n > 0 && at(&p) == ground_with(&[vec![tile((1, 1), 9)]], 32));
    let again = run("turned-again", &h, &first, &packets, &[0, 1, 2]);
    assert_eq!(again.began, ran.began);
    assert!(again.gens == ran.gens, "a restart writes the same files");

    let small = [laid(&h, 0, Audience::Everyone, tiles(16))];
    let ran = run("turned-small", &h, &small, &[turn(1), hill(2, 5)], &[]);
    assert_eq!(ran.began.len(), 1, "nothing for the page to load again");
    let of = &ran.gens[&ran.began[0]];
    assert_eq!(format_of(&of["baseline"]), Value::Uint(FORMAT));
    assert!(of.keys().all(|n| !n.starts_with("f/")));

    // Turned back, it begins the next, which holds none of the records between for a build that reads no blocks: also
    // where the writer that finds it turned back was opened after the turn, in the generation the turn stands in.
    let back = |seq| {
        let change = set(h.zone, replica::tree::F_IN_BLOCKS, replica::tree::unmark());
        wrote(seq, h.zone, change)
    };
    let ran = run("back", &h, &small, &[turn(1), back(2)], &[]);
    assert_eq!(ran.began.len(), 2);
    let again = run("back-again", &h, &small, &[turn(1), back(2)], &[0]);
    assert_eq!(again.began, ran.began);
}

/// One that shrinks below the line goes on in sheets to its generation's end, and the next gives it whole again.
#[test]
fn a_ground_that_shrinks_below_the_line_is_given_whole_from_the_next_generation() {
    let h = begun();
    let rows = |seq, rows: Vec<Value>, len| {
        let change = Change::Rows {
            node: ground_id(),
            field: TILES,
            rows,
            len,
        };
        wrote(seq, ground_id(), change)
    };
    // 7 by 7 squares, and four tiles beyond them at the list's end.
    let mut now: Vec<Value> = (0..28 * 28)
        .map(|k| tile((k % 28 - 16, k / 28 - 16), 0))
        .collect();
    now.extend((0..4).map(|k| tile((14 + k, 0), 0)));
    let first = [laid(&h, 0, Audience::Everyone, now.clone())];
    let mut packets = vec![rows(1, vec![tile((1, 1), 5)], None)];
    let mut grounds = vec![tile((1, 1), 5)];
    packets.push(rows(2, vec![], Some(28 * 28)));
    for (seq, up) in [(3, 7), (4, 9), (5, 11)] {
        packets.push(rows(seq, vec![tile((1, 1), up)], None));
        grounds.push(tile((1, 1), up));
    }
    let hill = 17 * 28 + 17;
    now[hill] = grounds[0].clone();
    let ran = run("shrunk", &h, &first, &packets, &[]);
    let formats: Vec<Value> = ran
        .began
        .iter()
        .map(|g| format_of(&ran.gens[g]["baseline"]))
        .collect();
    assert_eq!(formats, [FAR_FORMAT, FORMAT].map(Value::Uint));
    let (before, after) = (&ran.gens[&ran.began[0]], &ran.gens[&ran.began[1]]);
    let mut p = PublicPlayer::start(h.stored(), &before["baseline"]).unwrap();
    for n in 0..3 {
        p.play(&before[&n.to_string()]).unwrap();
        if n > 0 {
            now.truncate(28 * 28);
            now[hill] = grounds[n - 1].clone();
        }
        let there = read(before, p.state()).expect("the ground");
        assert!(
            there == by_place(now.clone()),
            "part {n}: all of it, no more"
        );
    }
    assert!(after.keys().all(|n| !n.starts_with("f/")));
    let mut p = PublicPlayer::start(h.stored(), &after["baseline"]).unwrap();
    for n in 0..=2 {
        assert!(told(p.state()) == Some(Value::Array(now.clone())), "{n}");
        if n < 2 {
            p.play(&after[&n.to_string()]).unwrap();
            now[hill] = grounds[n + 2].clone();
        }
    }
    let again = run("shrunk-again", &h, &first, &packets, &[0, 1, 2, 3, 4]);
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

/// So are what a closed container holds and tiles that their kind keeps to some, though everybody may see the ground's
/// node: the same world without that rule has the files.
#[test]
fn a_ground_in_a_closed_container_or_with_kept_tiles_has_no_files() {
    let h = begun();
    let kept = replica::rules::json::parse(
        r#"{"state": {"kept": {"n": 25, "audience": {"rule": "owner"}}}}"#,
    );
    let kind = replica::world_model::plain(h.kinds[0].as_str()).to_owned();
    let kept = Closed::of(&[(kind, kept.unwrap())]);
    let holder = Id::new(Scope([72; 16]), 3).unwrap();
    let mut inside = laid(&h, 1, Audience::Everyone, tiles(32));
    if let Body::Changes(cs) = &mut inside.body
        && let Change::Create { pose, .. } = &mut cs[0].change
    {
        pose.frame.node = holder;
        pose.support = Support::Surface {
            surface: holder,
            height: 0,
        };
        inside.envelope.node = holder;
    }
    let inside = vec![i3948_create(&h, 0, holder, h.zone, 5), inside];
    let open = vec![laid(&h, 0, Audience::Everyone, tiles(32))];
    for (what, first, rule) in [("closed", inside, i3948_closed(&h)), ("tiles", open, kept)] {
        for (hides, rule) in [(true, rule), (false, Closed::default())] {
            let seq = first.len() as u64;
            let hill = Change::Rows {
                node: ground_id(),
                field: TILES,
                rows: vec![tile((1, 1), 5)],
                len: None,
            };
            let packets = [
                w3e_create(&h, seq, body_id(), h.zone, Audience::Everyone),
                wrote(seq + 1, ground_id(), hill),
            ];
            let ran = run_in(
                &format!("{what}-{hides}"),
                &h,
                &first,
                &packets,
                (&[], &[]),
                rule,
            );
            for files in ran.gens.values() {
                let (format, some) = if hides {
                    (FORMAT, false)
                } else {
                    (FAR_FORMAT, true)
                };
                assert_eq!(format_of(&files["baseline"]), Value::Uint(format), "{what}");
                assert_eq!(files.keys().any(|n| n.starts_with("f/")), some, "{what}");
                let mut p = PublicPlayer::start(h.stored(), &files["baseline"]).unwrap();
                assert_eq!(told(p.state()).is_some(), some, "{what}");
                let mut n = 0;
                while let Some(part) = files.get(&n.to_string()) {
                    p.play(part).unwrap();
                    assert_eq!(told(p.state()).is_some(), some, "{what}: part {n}");
                    n += 1;
                }
                assert!(n > 0, "{what}: parts");
            }
        }
    }
}

/// One tile in each of 50 squares: over the line with the fewest and smallest files.
fn thin() -> Vec<Value> {
    (0..50)
        .map(|k| tile((k % 8 * 4 - 16, k / 8 * 4 - 16), 0))
        .collect()
}

/// Reads all that the disk holds now as a page may: each generation's first file, each part after it, and every ground
/// file that any of them names. How many of these states gave the ground.
fn all_read(h: &Header, dir: &Path, at: &str) -> usize {
    let mut grounds = 0;
    for g in fs::read_dir(dir.join("g")).unwrap().flatten() {
        let files = under(&g.path());
        let Some(baseline) = files.get("baseline") else {
            continue;
        };
        if format_of(baseline) != Value::Uint(FAR_FORMAT) {
            continue;
        }
        let mut p = PublicPlayer::start(h.stored(), baseline).unwrap();
        let mut n = 0;
        loop {
            let ground = read(&files, p.state()).unwrap_or_else(|| panic!("{at}: no ground"));
            assert_eq!(ground.len(), 50, "{at}: its tiles");
            grounds += 1;
            let Some(part) = files.get(&n.to_string()) else {
                break;
            };
            p.play(part).unwrap();
            n += 1;
        }
    }
    grounds
}

/// A kill at a file, a sync or a naming, with the disk keeping up or not, never leaves a first file or a part on the disk
/// that names a ground file which is not there; and a restart leaves the files of a writer never killed.
#[test]
fn a_kill_never_leaves_a_name_without_its_ground_file() {
    use directoryd::directory::store::Memory;
    let h = begun();
    let d = scratch("far-kill");
    let hill = |seq, at, up| {
        let change = Change::Rows {
            node: ground_id(),
            field: TILES,
            rows: vec![tile(at, up)],
            len: None,
        };
        wrote(seq, ground_id(), change)
    };
    let step = |seq| wrote(seq, body_id(), set(body_id(), 40, Value::Uint(seq)));
    // The ground comes with the first record, so its generation is begun by a rollover, and the next by another.
    let records: Vec<Vec<u8>> = [
        laid(&h, 0, Audience::Everyone, thin()),
        w3e_create(&h, 1, body_id(), h.zone, Audience::Everyone),
        hill(2, (0, 0), 500),
        step(3),
        hill(4, (-16, -16), 700),
        hill(5, (0, 0), 900),
        step(6),
    ]
    .into_iter()
    .map(|e| w3e_packet(&h, vec![e]))
    .collect();
    let all = records.len() as u64;
    let generations = |dir: &Path| -> BTreeMap<String, BTreeMap<String, Vec<u8>>> {
        fs::read_dir(dir.join("g"))
            .unwrap()
            .flatten()
            .map(|g| (g.file_name().into_string().unwrap(), under(&g.path())))
            .collect()
    };
    let reference = {
        let store = Memory::default();
        let mut w = beside_writer(&d.join("ref-views"), &d.join("ref-spool"), &store, &h, 3);
        for (r, record) in records.iter().enumerate() {
            w.push(r as u64, record).unwrap();
            w.flush().unwrap();
        }
        assert!(all_read(&h, &w.dir, "never killed") >= all as usize);
        generations(&w.dir)
    };
    let far = |g: &&BTreeMap<String, Vec<u8>>| format_of(&g["baseline"]) == Value::Uint(FAR_FORMAT);
    assert!(reference.values().filter(far).count() >= 2, "two rollovers");
    let mut kills = [[0; 2]; 3];
    for (point, waiting) in [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)] {
        // Of every three names two, one with the disk keeping up and one without: a hill alone makes two files or more.
        // Of the syncs each other one, and of the writings, which a name follows, each tenth.
        for n in (1 + waiting as u64..).step_by([10, 2, 3][point]) {
            let what = ["a writing", "a sync", "a name"][point];
            let at = format!("a kill at {what}, the {n}th, waiting {waiting}");
            let run = d.join(format!("{point}-{waiting}-{n}"));
            let (views, spool) = (run.join("views"), run.join("spool"));
            let store = Memory::default();
            let mut out = beside_writer(&views, &spool, &store, &h, 3);
            let held = (waiting == 1).then(held_disk);
            [
                &crate::view_out::io::KILL_WRITE_AT,
                &crate::view_out::io::KILL_SYNC_AT,
                &crate::view_out::io::KILL_AT,
            ][point]
                .set(n);
            out.write_beside().unwrap();
            let mut pushed = Ok(());
            for (r, record) in records.iter().enumerate() {
                pushed = out.push(r as u64, record).and_then(|()| out.flush());
                if pushed.is_err() {
                    break;
                }
            }
            if let Some(held) = held {
                held.store(false, std::sync::atomic::Ordering::Release);
            }
            let killed = pushed.and_then(|()| out.wait_written()).is_err();
            let dir = out.dir.clone();
            drop(out);
            all_read(&h, &dir, &at);
            if !killed {
                break;
            }
            kills[point][waiting] += 1;
            let mut again = beside_writer(&views, &spool, &store, &h, 3);
            for r in again.source_cursor()..all {
                again.push(r, &records[r as usize]).unwrap();
                again.flush().unwrap();
            }
            drop(again);
            assert!(generations(&dir) == reference, "{at}: the files after it");
            fs::remove_dir_all(&run).unwrap();
        }
    }
    println!("{kills:?} kills (a writing, a sync, a name; the disk keeping up, or not)");
    assert!(kills[2][0] > 35, "all along the ground's files: {kills:?}");
    fs::remove_dir_all(&d).unwrap();
}

/// The same while a writer opens over a ground that is already large, with nothing served yet.
#[test]
fn a_kill_while_a_large_ground_is_first_written_leaves_no_name_without_its_file() {
    let h = begun();
    let d = scratch("far-kill-open");
    let mut world = Replica::start(h.stored()).unwrap();
    let first = laid(&h, 0, Audience::Everyone, thin());
    world.apply_bytes(&w3e_packet(&h, vec![first])).unwrap();
    let checkpoint = w3e_checkpoint(&d.join("checkpoint"), &h, &mut world, 0);
    let mut kills = 0;
    for n in 1.. {
        let views = d.join(n.to_string());
        let store = directoryd::directory::store::Memory::default();
        let open = || {
            let start = PublicStart {
                names: None,
                root: &views,
                header: &h,
                key: key(&h),
                initial: Replica::restored(h.clone(), world.tree().frozen(), world.version()),
                record: 0,
                checkpoint: Some(checkpoint.clone()),
                text: None,
                clock_seed: None,
                history: None,
            };
            PublicWriter::open(start, &store).map(|w| w.dir.clone())
        };
        let dir = views.join(stream::dir(&h, &key(&h)));
        crate::view_out::io::KILL_AT.set(n);
        let killed = open().is_err();
        crate::view_out::io::KILL_AT.set(0);
        crate::view_out::io::KILLED.set(false);
        if dir.join("g").is_dir() {
            all_read(&h, &dir, &format!("a kill at the {n}th name"));
        }
        if !killed {
            break;
        }
        kills += 1;
        assert_eq!(all_read(&h, &open().unwrap(), "opened again"), 1);
        fs::remove_dir_all(&views).unwrap();
    }
    println!("{kills} kills while it opened");
    assert!(kills >= 54, "each of the ground's files: {kills}");
    fs::remove_dir_all(&d).unwrap();
}
