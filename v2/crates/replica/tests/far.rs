//! A large ground as the page gets it (`replica::stream::far`, #10197): its sheets say what the tiles do, its files are
//! the tiles byte for byte, an edit makes anew only what it touched, and a file that is not the one asked for is refused.

use replica::effects::{FIXTURE_HEADER, Header, Refusal, fixture_bytes};
use replica::encode::Value;
use replica::ids::{Hash, Id, Purpose};
use replica::stream::far::{
    CELLS, Far, File, NONE, OUTSIDE, POINTS, SQUARES, STEP, Sheet, TILE_SIZE, TILES, large,
    read_square, sheet_of,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type At = (i64, i64);
type Fields = BTreeMap<u64, Value>;
type Ground = dyn Fn(i64, i64) -> i32;

/// A tile's side in metres, and tiles along a square's.
const TILE: i64 = 64;
const ACROSS: i64 = 4;

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

/// The tile at `at` in `cells` cells a side, its heights in mm from the metre each point lies on.
fn tile(at: At, cells: i64, height: &Ground) -> Value {
    let step = TILE / cells;
    let y = |i: i64, j: i64| height(at.0 * TILE + i * step, at.1 * TILE + j * step);
    let mut heights = Vec::new();
    let mut classes = Vec::new();
    for j in 0..=cells {
        for i in 0..=cells {
            heights.extend_from_slice(&y(i, j).to_le_bytes());
            if i < cells && j < cells {
                classes.push(if y(i, j) < 0 { 1 } else { 0 });
            }
        }
    }
    Value::Array(vec![
        int(at.0),
        int(at.1),
        Value::Bytes(heights),
        Value::Bytes(classes),
    ])
}

/// The tiles from `from` up to `to`, row by row.
fn ground(from: At, to: At, cells: i64, height: &Ground) -> Vec<Value> {
    let rows = (from.1..to.1).flat_map(|z| (from.0..to.0).map(move |x| (x, z)));
    rows.map(|at| tile(at, cells, height)).collect()
}

fn fields(rows: Vec<Value>) -> Arc<Fields> {
    Arc::new(Fields::from([
        (TILE_SIZE, Value::Uint(TILE as u64 * 1000)),
        (TILES, Value::Array(rows)),
    ]))
}

fn node(n: u64) -> Id {
    let zone = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap());
    Id::new(zone.unwrap().zone.scope(), n).unwrap()
}

fn id() -> Id {
    node(10)
}

/// Hills with a slope both ways and a river below nought.
fn hills(x: i64, z: i64) -> i32 {
    let wave = |n: i64, over: i64| (n.rem_euclid(over) - over / 2).abs();
    (wave(x, 700) * 90 + wave(z + x / 3, 420) * 140 - 9_000) as i32
}

/// Heights that do not pack.
fn noise(x: i64, z: i64) -> i32 {
    let mut n = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (z as u64).rotate_left(32);
    n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (n >> 44) as i32
}

/// The sheets a state's field names, read from the files.
fn sheets(field: &Value, files: &BTreeMap<Hash, Vec<u8>>) -> BTreeMap<At, Sheet> {
    let Value::Map(m) = field else {
        panic!("the field names sheets")
    };
    assert_eq!(m.get(&1), Some(&Value::Uint(1)));
    let Some(Value::Array(named)) = m.get(&2) else {
        panic!("a list of sheets")
    };
    let number = |v: &Value| match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a place is a number"),
    };
    named
        .iter()
        .map(|s| {
            let Value::Array(s) = s else {
                panic!("a sheet's name is a list")
            };
            let [x, z, Value::Bytes(hash), Value::Uint(bytes)] = s.as_slice() else {
                panic!("[sx, sz, hash, bytes]")
            };
            let (at, hash) = ((number(x), number(z)), Hash::from_bytes(hash).unwrap());
            let file = &files[&hash];
            assert_eq!(file.len() as u64, *bytes);
            (at, Sheet::read(at, &hash.to_bytes(), file).unwrap())
        })
        .collect()
}

fn kept(files: Vec<File>, by: &mut BTreeMap<Hash, Vec<u8>>) -> BTreeSet<Hash> {
    let names = files.iter().map(|(hash, _)| *hash).collect();
    by.extend(files);
    names
}

/// 9 by 8 squares round the middle, not on a sheet's border: 2,304 by 2,048 m.
fn wide(cells: i64, height: &Ground) -> Vec<Value> {
    ground((-20, -16), (16, 16), cells, height)
}

#[test]
fn a_sheet_says_what_the_tiles_do() {
    let cells = 16;
    let f = fields(wide(cells, &hills));
    assert!(large(&f));
    let (mut far, mut files) = (Far::default(), BTreeMap::new());
    let field = far.field(id(), &f, false).unwrap().expect("sheets");
    kept(far.take(), &mut files);
    let Value::Map(m) = &field else {
        panic!("the field names sheets")
    };
    let ends = [-20, -16, 16, 16].map(|t: i64| int(t * TILE));
    assert_eq!(m[&3], Value::Array(ends.into()), "how far the ground goes");
    let sheets = sheets(&field, &files);
    // -20..16 by -16..16 tiles are -5..4 by -4..4 squares, in four sheets.
    assert_eq!(
        sheets.keys().copied().collect::<Vec<_>>(),
        [(-1, -1), (-1, 0), (0, -1), (0, 0)]
    );
    let inside = |x: i64, z: i64| {
        (-20 * TILE..=16 * TILE).contains(&x) && (-16 * TILE..=16 * TILE).contains(&z)
    };
    let mut squares = 0;
    let mut classes = BTreeSet::new();
    for (at, s) in &sheets {
        let from = (at.0 * 2048, at.1 * 2048);
        for p in 0..POINTS * POINTS {
            let (i, j) = ((p % POINTS) as i64, (p / POINTS) as i64);
            let (x, z) = (from.0 + i * STEP, from.1 + j * STEP);
            let here = if inside(x, z) { hills(x, z) } else { NONE };
            assert_eq!(s.heights[p], here, "the ground's own height at {x}, {z}");
            if here == NONE {
                assert_eq!((s.slope_x[p], s.slope_z[p], s.steepest[p]), (0, 0, 0));
            }
        }
        for c in 0..CELLS * CELLS {
            let (i, j) = ((c % CELLS) as i64, (c / CELLS) as i64);
            let (x, z) = (from.0 + i * STEP, from.1 + j * STEP);
            if !(inside(x, z) && inside(x + STEP, z + STEP)) {
                assert_eq!(
                    (s.lowest[c], s.highest[c], s.classes[c]),
                    (NONE, NONE, OUTSIDE)
                );
                continue;
            }
            let step = TILE / cells;
            let steps = || (0..=STEP / step).map(move |k| k * step);
            let all: Vec<i32> = steps()
                .flat_map(|b| steps().map(move |a| hills(x + a, z + b)))
                .collect();
            assert_eq!(s.lowest[c], *all.iter().min().unwrap());
            assert_eq!(s.highest[c], *all.iter().max().unwrap());
            // What most of its ground is: `tile` gives a class to each small cell by its first corner.
            let corners = || (0..STEP / step).map(move |k| k * step);
            let under = corners()
                .flat_map(|b| corners().map(move |a| (a, b)))
                .filter(|(a, b)| hills(x + a, z + b) < 0)
                .count() as i64;
            let most = u8::from(under * 2 > (STEP / step).pow(2));
            assert_eq!(s.classes[c], most, "the ground's class at {x}, {z}");
            classes.insert(most);
        }
        for q in &s.squares {
            squares += 1;
            assert_eq!(sheet_of(q.at), *at);
            let file = &files[&q.hash];
            assert_eq!(file.len() as u64, q.bytes);
            let rows = read_square(id(), q.at, &q.hash.to_bytes(), file).unwrap();
            let from = (q.at.0 * ACROSS, q.at.1 * ACROSS);
            let own = ground(from, (from.0 + ACROSS, from.1 + ACROSS), cells, &hills);
            assert_eq!(rows, own, "a square's file is its tiles, byte for byte");
            // What the page draws from the sheet there is within `miss` of the ground, and somewhere as far off.
            let mut miss = 0.0_f64;
            let step = TILE / cells;
            let side = ACROSS * TILE;
            for z in (0..=side).step_by(step as usize) {
                for x in (0..=side).step_by(step as usize) {
                    let (x, z) = (q.at.0 * side + x, q.at.1 * side + z);
                    let (cx, cz) = (x.div_euclid(STEP) * STEP, z.div_euclid(STEP) * STEP);
                    let (s, r) = ((x - cx) as f64 / 32.0, (z - cz) as f64 / 32.0);
                    let h = |i: i64, j: i64| f64::from(hills(cx + i * STEP, cz + j * STEP));
                    let drawn = if s + r <= 1.0 {
                        h(0, 0) + (h(1, 0) - h(0, 0)) * s + (h(0, 1) - h(0, 0)) * r
                    } else {
                        h(1, 1) + (h(0, 1) - h(1, 1)) * (1.0 - s) + (h(1, 0) - h(1, 1)) * (1.0 - r)
                    };
                    miss = miss.max((f64::from(hills(x, z)) - drawn).abs());
                }
            }
            assert_eq!(f64::from(q.miss), miss.ceil(), "square {:?}", q.at);
        }
    }
    assert_eq!(squares, 72);
    assert_eq!(classes.len(), 2, "both classes are somewhere");
    // Neighbours hold the same edge.
    let (west, east) = (&sheets[&(-1, 0)], &sheets[&(0, 0)]);
    let (south, last) = (&sheets[&(0, -1)], POINTS - 1);
    for k in 0..POINTS {
        for (a, p, b, q) in [
            (west, k * POINTS + last, east, k * POINTS),
            (south, last * POINTS + k, east, k),
        ] {
            assert_eq!(a.heights[p], b.heights[q]);
            assert_eq!((a.slope_x[p], a.slope_z[p]), (b.slope_x[q], b.slope_z[q]));
            assert_eq!(a.steepest[p], b.steepest[q]);
        }
    }
}

#[test]
fn a_slope_is_the_grounds_own() {
    // 1 in 4 up to +x, 1 in 8 down to +z, everywhere, the ground's edge too.
    let f = fields(wide(16, &|x, z| (x * 250 - z * 125) as i32));
    let (mut far, mut files) = (Far::default(), BTreeMap::new());
    let field = far.field(id(), &f, false).unwrap().expect("sheets");
    kept(far.take(), &mut files);
    for s in sheets(&field, &files).values() {
        for p in (0..POINTS * POINTS).filter(|p| s.heights[*p] != NONE) {
            assert_eq!((s.slope_x[p], s.slope_z[p]), (256, -128));
            // 255 times the root of 1/16 and 1/64.
            assert_eq!(s.steepest[p], 71);
        }
        assert!(s.squares.iter().all(|q| q.miss == 0));
    }
}

#[test]
fn an_edit_makes_anew_only_what_it_touched_and_the_same_files_as_a_start() {
    let cells = 16;
    let mut rows = wide(cells, &hills);
    let (mut far, mut files) = (Far::default(), BTreeMap::new());
    far.field(id(), &fields(rows.clone()), false).unwrap();
    let first = kept(far.take(), &mut files);
    assert_eq!(first.len(), 72 + 4);
    assert_eq!(first, far.named());
    let raised = |by: i32| move |x: i64, z: i64| hills(x, z) + by;
    // The tile's place, and the sheets it gives points to.
    for (at, touched) in [((5, 5), 1), ((0, 5), 2), ((0, 0), 4), ((-20, 15), 1)] {
        let i = rows
            .iter()
            .position(|r| matches!(r, Value::Array(r) if r[0] == int(at.0) && r[1] == int(at.1)));
        rows[i.unwrap()] = tile(at, cells, &raised(1_000));
        let field = far.field(id(), &fields(rows.clone()), true).unwrap();
        let new = kept(far.take(), &mut files);
        assert_eq!(
            new.len(),
            1 + touched,
            "one square and {touched} sheets for {at:?}"
        );
        let mut anew = Far::default();
        assert_eq!(
            anew.field(id(), &fields(rows.clone()), true).unwrap(),
            field
        );
        assert_eq!(anew.named(), far.named(), "the same names as a start's");
        assert!(far.named().iter().all(|h| files.contains_key(h)));
        sheets(&field.unwrap(), &files);
    }
    // The same fields again name the same and give nothing new.
    let now = fields(rows.clone());
    let field = far.field(id(), &now, true).unwrap();
    assert_eq!(far.field(id(), &now, true).unwrap(), field);
    assert!(far.take().is_empty());
    // Tiles taken off, put on and moved in the list: as a start's, each time.
    let mut at = 11_usize;
    for k in 0..12 {
        at = (at * 7919 + 13) % rows.len();
        match k % 3 {
            0 => drop(rows.remove(at)),
            1 => rows.push(tile((16 + i64::from(k), 3), cells, &raised(k))),
            _ => rows.swap(at, 0),
        }
        let field = far.field(id(), &fields(rows.clone()), true).unwrap();
        kept(far.take(), &mut files);
        let mut anew = Far::default();
        assert_eq!(
            anew.field(id(), &fields(rows.clone()), true).unwrap(),
            field,
            "step {k}"
        );
        assert_eq!(anew.named(), far.named(), "step {k}");
        assert!(far.named().iter().all(|h| files.contains_key(h)));
    }
}

#[test]
fn only_ground_past_the_line_is_given_so_and_goes_on_once_begun() {
    let of = |from: At, to: At| fields(ground(from, to, 16, &hills));
    // 7 by 7 squares, and one tile in a fiftieth.
    let small = of((0, 0), (28, 28));
    assert!(!large(&small));
    let Some(Value::Array(rows)) = small.get(&TILES) else {
        panic!("tiles")
    };
    let mut more = rows.clone();
    more.push(tile((28, 0), 16, &hills));
    assert!(large(&fields(more.clone())));
    let mut far = Far::default();
    assert_eq!(far.field(id(), &small, false).unwrap(), None);
    assert!(far.take().is_empty() && far.named().is_empty());
    assert!(far.field(id(), &small, true).unwrap().is_some());
    // Tiles of another side, or rows that are not tiles, are given as they are.
    let mut other = (*fields(more.clone())).clone();
    other.insert(TILE_SIZE, Value::Uint(32_000));
    assert!(!large(&other));
    if let Value::Array(row) = &mut more[3] {
        row.push(Value::Uint(1));
    }
    assert!(!large(&fields(more)));
}

#[test]
fn a_file_that_is_not_the_one_asked_for_is_refused() {
    let f = fields(wide(16, &hills));
    let (mut far, mut files) = (Far::default(), BTreeMap::new());
    let field = far.field(id(), &f, false).unwrap().unwrap();
    kept(far.take(), &mut files);
    let sheets = sheets(&field, &files);
    let q = &sheets[&(0, 0)].squares[0];
    let (name, file) = (q.hash.to_bytes(), &files[&q.hash]);
    let refused = |r: Result<Vec<Value>, Refusal>| r.expect_err("refused").name;
    let beside = (q.at.0 + 1, q.at.1);
    refused(read_square(id(), beside, &name, file));
    refused(read_square(node(11), q.at, &name, file));
    let mut torn = file.clone();
    torn[40] ^= 1;
    assert_eq!(
        refused(read_square(id(), q.at, &name, &torn)),
        "ground-file"
    );
    assert_eq!(
        refused(read_square(id(), q.at, &name, &file[..40])),
        "ground-file"
    );
    // A sheet's file is no square's, whatever name it is asked by; and a sheet at another place is not this one.
    let sheet = sheets[&(0, 0)].file().unwrap();
    let hash = Hash::of(Purpose::Sheet, &sheet).to_bytes();
    assert_eq!(
        refused(read_square(id(), q.at, &hash, &sheet)),
        "ground-file"
    );
    assert!(Sheet::read((0, 0), &hash, &sheet).is_ok());
    assert_eq!(
        Sheet::read((0, 1), &hash, &sheet)
            .expect_err("refused")
            .name,
        "ground-file"
    );
    let mut torn = sheet.clone();
    torn[100] ^= 1;
    assert_eq!(
        Sheet::read((0, 0), &hash, &torn).expect_err("refused").name,
        "ground-file"
    );
}

/// What a page fetches before its first picture: a whole sheet of tiles in cells of a metre, on even ground, on hills and
/// on ground that does not pack.
#[test]
fn a_sheet_is_small_whatever_its_ground() {
    let across = SQUARES * ACROSS;
    let far_ground = |height: &Ground| {
        // Whole tiles in the first sheet, and a few coarse ones past it to be over the line.
        let mut rows = ground((0, 0), (across, across), 64, height);
        rows.extend(ground((across, 0), (across + 1, across), 16, height));
        rows
    };
    for (what, height, most) in [
        ("even", &(|_, _| 0) as &Ground, 8 << 10),
        ("hills", &hills, 64 << 10),
        ("noise", &noise, 112 << 10),
    ] {
        let mut far = Far::default();
        let field = far.field(id(), &fields(far_ground(height)), false).unwrap();
        let mut files = BTreeMap::new();
        kept(far.take(), &mut files);
        let sheets = sheets(&field.unwrap(), &files);
        let bytes = sheets[&(0, 0)].file().unwrap().len();
        let squares: u64 = sheets[&(0, 0)].squares.iter().map(|q| q.bytes).sum();
        println!("{what}: a sheet {bytes} bytes, its 64 squares {squares}");
        assert!(bytes < most, "{what}: {bytes} bytes");
    }
}
