//! A large ground as the page gets it (#10197): the public stream's first file held every tile, 86 MB at 4 km a side,
//! which no page could unpack. In a generation of [`super::public::FAR_FORMAT`] it holds none. The ground's tiles are
//! given in three layers, each naming the next by its hash, so that a page can check every byte and an edit changes only
//! the names of what it touched:
//!
//! 1. **In the stream's state** the field of tiles is `{1: 1, 2: [[sx, sz, hash, bytes], ...], 3: [x0, z0, x1, z1]}`: the
//!    ground's sheets, and the box it covers in metres.
//! 2. **A sheet** ([`Sheet`]) is a file: [`SQUARES`] by [`SQUARES`] squares, 2,048 m a side, the ground every 32 m with
//!    what a page needs to draw it from afar and to know where that is not enough. It names its squares.
//! 3. **A square** is a file: the block of 4 by 4 tiles that a Soul's copy holds too (`tree::blocks`), byte for byte.
//!
//! All of it follows from the field's value and its node's id alone: a page's file is the same from every writer, and a
//! writer started again names the same files. Which worlds: those whose header keeps tiles in blocks, with ground in more
//! than [`SQUARES_MOST`] squares ([`large`]). Any other world's stream is as it was, byte for byte.

use crate::encode::{Value, decode, encode};
use crate::ids::{Hash, Id, Purpose};
use crate::tree::blocks::{self, At, Of};
use crate::world_model::Audience;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{lz, refuse};

type R<T> = Result<T, crate::effects::Refusal>;
type Fields = BTreeMap<u64, Value>;

/// The open ground's fields, as the import names them (`sim::ground::scene`): a tile's side in mm, and its tiles
/// `[tx, tz, heights in mm, classes]`.
pub const TILE_SIZE: u64 = 24;
pub const TILES: u64 = 25;

/// Ground in more squares than this is given as sheets: above 1.5 to 1.8 km a side, as it lies on the squares.
pub const SQUARES_MOST: usize = 49;
/// Squares along a sheet's side.
pub const SQUARES: i64 = 8;
/// A square's tiles along one side.
pub const SQUARE_TILES: i64 = blocks::SIDE;
/// A tile's side, in metres and in the field's mm: the only one with a point every 32 m.
const TILE_M: i64 = 64;
/// A sheet's points and cells along a side, one every [`STEP`] metres; the points at its edges are its neighbours' too.
pub const POINTS: usize = 65;
pub const CELLS: usize = 64;
pub const STEP: i64 = 32;
/// Tiles along a sheet's side.
const TILES_ACROSS: i64 = SQUARES * blocks::SIDE;
/// A height where there is no ground.
pub const NONE: i32 = i32::MIN;
/// What a cell with no ground, or most of it outside, is.
pub const OUTSIDE: u8 = 4;
/// A slope of 1 in a sheet's mean slopes; its steepest slopes reach 1 at 255.
pub const SLOPE_ONE: i64 = 1024;

const FORM: u64 = 1;
/// The most bytes a sheet unpacks to: 80 KB of numbers and 64 names are far below it.
const SHEET_MOST: usize = 1 << 20;

fn bad<T>(what: &str) -> R<T> {
    refuse("ground-file", what)
}

/// A row's place and its two byte strings, when it is a tile of [`TILE_M`] metres in cells of whole parts of 16 m.
fn tile(row: &Value) -> Option<(At, &[u8], &[u8])> {
    let Value::Array(row) = row else { return None };
    let [x, z, Value::Bytes(heights), Value::Bytes(classes)] = row.as_slice() else {
        return None;
    };
    let n = classes.len().isqrt();
    let fits = n >= 4
        && (TILE_M as usize).is_multiple_of(n)
        && n * n == classes.len()
        && heights.len() == (n + 1) * (n + 1) * 4;
    fits.then_some(((blocks::number(x)?, blocks::number(z)?), heights, classes))
}

/// The square each row of a node's tiles lies in, when they are given as sheets: ground in more than [`SQUARES_MOST`]
/// squares, all of it tiles this module reads. `begun`: a generation that gives them so goes on, however few are left.
fn squares(fields: &Fields, begun: bool) -> Option<Vec<At>> {
    let v = fields.get(&TILES)?;
    if fields.get(&TILE_SIZE) != Some(&Value::Uint(TILE_M as u64 * 1000)) {
        return None;
    }
    let at = blocks::squares(TILES, v)?;
    let Value::Array(rows) = v else { return None };
    let enough = begun || at.iter().collect::<BTreeSet<_>>().len() > SQUARES_MOST;
    (enough && rows.iter().all(|r| tile(r).is_some())).then_some(at)
}

/// Whether a node's tiles are too many for a stream's first file.
pub fn large(fields: &Fields) -> bool {
    squares(fields, false).is_some()
}

// --- What a tile gives its sheet ---------------------------------------------------------------------------------------

/// A tile's cell of 32 m.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    low: i32,
    high: i32,
    most: u8,
    /// The steepest slope of its triangles, 255 a slope of 1 or more.
    steep: u8,
    /// How far the ground leaves the cell's two triangles, mm rounded up.
    miss: u32,
}

/// What a tile gives: at its 3 by 3 points its height, and the rise and the run of its ground within 16 m to +x and to
/// +z; and its 2 by 2 cells. A point on a tile's edge takes what the tiles round it give together.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Given {
    height: [i32; 9],
    rise: [[i64; 2]; 9],
    run: [[i64; 2]; 9],
    cells: [Cell; 4],
}

impl Given {
    fn of(heights: &[u8], classes: &[u8]) -> Given {
        let n = classes.len().isqrt();
        let h = |i: usize, j: usize| {
            let at = (j * (n + 1) + i) * 4;
            i32::from_le_bytes([
                heights[at],
                heights[at + 1],
                heights[at + 2],
                heights[at + 3],
            ])
        };
        let (half, quarter, cell_mm) = (n / 2, n / 4, TILE_M * 1000 / n as i64);
        let mut g = Given {
            height: [0; 9],
            rise: [[0; 2]; 9],
            run: [[0; 2]; 9],
            cells: [Cell::default(); 4],
        };
        for k in 0..9 {
            let (i, j) = ((k % 3) * half, (k / 3) * half);
            g.height[k] = h(i, j);
            let near = |c: usize| (c.saturating_sub(quarter), (c + quarter).min(n));
            let ((i0, i1), (j0, j1)) = (near(i), near(j));
            for along in j0..=j1 {
                g.rise[k][0] += i64::from(h(i1, along)) - i64::from(h(i0, along));
            }
            for along in i0..=i1 {
                g.rise[k][1] += i64::from(h(along, j1)) - i64::from(h(along, j0));
            }
            g.run[k] = [
                (j1 - j0 + 1) as i64 * (i1 - i0) as i64 * cell_mm,
                (i1 - i0 + 1) as i64 * (j1 - j0) as i64 * cell_mm,
            ];
        }
        for k in 0..4 {
            let (i0, j0) = ((k % 2) * half, (k / 2) * half);
            let at = |i: usize, j: usize| i64::from(h(i0 + i, j0 + j));
            let m = half as i64;
            let (a, b, c, d) = (at(0, 0), at(half, 0), at(0, half), at(half, half));
            let (mut low, mut high, mut miss) = (i64::MAX, i64::MIN, 0);
            for j in 0..=half {
                for i in 0..=half {
                    let y = at(i, j);
                    (low, high) = (low.min(y), high.max(y));
                    let (s, r) = (i as i64, j as i64);
                    // The page's two triangles of a cell, times `m`.
                    let drawn = if s + r <= m {
                        a * m + (b - a) * s + (c - a) * r
                    } else {
                        d * m + (c - d) * (m - s) + (b - d) * (m - r)
                    };
                    miss = miss.max((y * m - drawn).abs());
                }
            }
            let (mut steepest, mut counts) = (0, [0u32; OUTSIDE as usize + 1]);
            for j in 0..half {
                for i in 0..half {
                    counts[usize::from(classes[(j0 + j) * n + i0 + i].min(OUTSIDE))] += 1;
                    let (p, q, r, s) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
                    let up =
                        |x: i64, z: i64| x.saturating_mul(x).saturating_add(z.saturating_mul(z));
                    steepest = up(q - p, r - p).max(up(s - r, s - q)).max(steepest);
                }
            }
            let most = (0..counts.len()).fold(0, |b, c| if counts[c] > counts[b] { c } else { b });
            // Compared squared: 255 from a slope of 1 on, and below it the whole part of 255 times the slope.
            let one = cell_mm * cell_mm;
            let steep = if steepest >= one {
                255
            } else {
                (steepest * 255 * 255 / one).isqrt() as u8
            };
            g.cells[k] = Cell {
                low: low as i32,
                high: high as i32,
                most: most as u8,
                steep,
                miss: u32::try_from(miss.div_euclid(m) + i64::from(miss.rem_euclid(m) > 0))
                    .unwrap_or(u32::MAX),
            };
        }
        g
    }
}

// --- A sheet -----------------------------------------------------------------------------------------------------------

/// A square as its sheet names it: its place, its file's hash and size, and how far its ground leaves the sheet's
/// triangles at most, mm rounded up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Square {
    pub at: At,
    pub hash: Hash,
    pub bytes: u64,
    pub miss: u32,
}

/// A sheet's ground, every grid row by row to +z, x first. Points: [`POINTS`] a side; cells: [`CELLS`] a side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// Its place: it covers `at * 2,048` m and 2,048 m on.
    pub at: At,
    /// At each point the ground's own height, mm; [`NONE`] where there is none.
    pub heights: Vec<i32>,
    /// At each point the mean slope of the ground within 16 m to +x and to +z, [`SLOPE_ONE`] a slope of 1.
    pub slope_x: Vec<i16>,
    pub slope_z: Vec<i16>,
    /// At each point the steepest slope in the cells that touch it, 255 a slope of 1 or more.
    pub steepest: Vec<u8>,
    /// In each cell its lowest and highest height, mm; [`NONE`] where there is no ground.
    pub lowest: Vec<i32>,
    pub highest: Vec<i32>,
    /// What most of each cell's metres are: 0 to walk, 1 to wade, 2 to swim, 3 too steep, [`OUTSIDE`].
    pub classes: Vec<u8>,
    /// Its squares with ground.
    pub squares: Vec<Square>,
}

impl Sheet {
    fn of(at: At, tiles: &BTreeMap<At, Given>, squares: Vec<Square>) -> Sheet {
        let mut s = Sheet {
            at,
            heights: vec![NONE; POINTS * POINTS],
            slope_x: vec![0; POINTS * POINTS],
            slope_z: vec![0; POINTS * POINTS],
            steepest: vec![0; POINTS * POINTS],
            lowest: vec![NONE; CELLS * CELLS],
            highest: vec![NONE; CELLS * CELLS],
            classes: vec![OUTSIDE; CELLS * CELLS],
            squares,
        };
        let from = (at.0 * TILES_ACROSS, at.1 * TILES_ACROSS);
        let mut slopes = vec![([0i64; 2], [0i64; 2]); POINTS * POINTS];
        // The tiles on its low side give their edge's points too. Of two tiles that hold a point the later is the one
        // to +z, then to +x, and its height stands, in each sheet the point is in.
        for tz in -1..=TILES_ACROSS {
            for tx in -1..=TILES_ACROSS {
                let Some(g) = tiles.get(&(from.0 + tx, from.1 + tz)) else {
                    continue;
                };
                let place = |k: usize, side: usize, of: usize| {
                    let (i, j) = (tx * 2 + (k % side) as i64, tz * 2 + (k / side) as i64);
                    let within = |c: i64| (0..of as i64).contains(&c);
                    (within(i) && within(j)).then(|| j as usize * of + i as usize)
                };
                for k in 0..9 {
                    if let Some(p) = place(k, 3, POINTS) {
                        s.heights[p] = g.height[k];
                        for way in 0..2 {
                            slopes[p].0[way] += g.rise[k][way];
                            slopes[p].1[way] += g.run[k][way];
                        }
                        // The tile's cells that touch the point.
                        for c in 0..4 {
                            let (ci, cj) = (c % 2, c / 2);
                            let touches = |p: usize, c: usize| p == c || p == c + 1;
                            if touches(k % 3, ci) && touches(k / 3, cj) {
                                s.steepest[p] = s.steepest[p].max(g.cells[c].steep);
                            }
                        }
                    }
                }
                for (k, c) in g.cells.iter().enumerate() {
                    if let Some(p) = place(k, 2, CELLS) {
                        (s.lowest[p], s.highest[p], s.classes[p]) = (c.low, c.high, c.most);
                    }
                }
            }
        }
        for (p, (rise, run)) in slopes.into_iter().enumerate() {
            let mean = |way: usize| match run[way] {
                0 => 0,
                // To the nearest, halves up: the same whatever machine reckons it.
                run_mm => (rise[way].saturating_mul(SLOPE_ONE * 2) + run_mm)
                    .div_euclid(run_mm * 2)
                    .clamp(i64::from(i16::MIN), i64::from(i16::MAX))
                    as i16,
            };
            (s.slope_x[p], s.slope_z[p]) = (mean(0), mean(1));
        }
        s
    }

    /// The sheet's file: `{1: form, 2: sx, 3: sz, 4 to 10: the grids, 11: [[x, z, hash, bytes, miss], ...]}`, packed. A
    /// grid of numbers is written as a tile's heights are in a block, as differences.
    pub fn file(&self) -> R<Vec<u8>> {
        let wide = |g: &[i16]| g.iter().map(|n| i32::from(*n)).collect::<Vec<_>>();
        let grid = |g: &[i32]| {
            blocks::folded(&Value::Bytes(
                g.iter().flat_map(|n| n.to_le_bytes()).collect(),
            ))
        };
        // How far the highest lies above the lowest: small numbers where the ground is even.
        let above: Vec<i32> = self
            .highest
            .iter()
            .zip(&self.lowest)
            .map(|(h, l)| h.wrapping_sub(*l))
            .collect();
        let squares = self.squares.iter().map(|q| {
            Value::Array(vec![
                crate::hash::int(q.at.0),
                crate::hash::int(q.at.1),
                q.hash.to_value(),
                Value::Uint(q.bytes),
                Value::Uint(u64::from(q.miss)),
            ])
        });
        let v = Value::Map(BTreeMap::from([
            (1, Value::Uint(FORM)),
            (2, crate::hash::int(self.at.0)),
            (3, crate::hash::int(self.at.1)),
            (4, grid(&self.heights)),
            (5, grid(&wide(&self.slope_x))),
            (6, grid(&wide(&self.slope_z))),
            (7, Value::Bytes(self.steepest.clone())),
            (8, grid(&self.lowest)),
            (9, grid(&above)),
            (10, Value::Bytes(self.classes.clone())),
            (11, Value::Array(squares.collect())),
        ]));
        encode(&v)
            .map(|b| lz::pack(&b))
            .or_else(|e| refuse("encoding", e.to_string()))
    }

    /// The sheet of a file that a stream's state names by `hash` as the one at `at`; refused when it is not that.
    pub fn read(at: At, hash: &[u8], file: &[u8]) -> R<Sheet> {
        if Hash::of(Purpose::Sheet, file).to_bytes() != hash {
            return bad("a sheet does not hash to its name");
        }
        if lz::length(file)? > SHEET_MOST {
            return bad("a sheet is larger than any is");
        }
        let Ok(Value::Map(mut m)) = decode(&lz::unpack(file)?).map(|d| d.value) else {
            return bad("a sheet is not a map");
        };
        let place = |v: Option<Value>| v.as_ref().and_then(blocks::number);
        if m.remove(&1) != Some(Value::Uint(FORM))
            || place(m.remove(&2)).zip(place(m.remove(&3))) != Some(at)
        {
            return bad("a sheet of another form or place");
        }
        let mut bytes = |k: u64, len: usize| match m.remove(&k).map(blocks::unfolded) {
            Some(Ok(Value::Bytes(b))) if b.len() == len => Ok(b),
            Some(Err(e)) => Err(e),
            _ => refuse("ground-file", format!("a sheet's grid {k}")),
        };
        let numbers = |b: Vec<u8>| -> Vec<i32> {
            b.chunks_exact(4)
                .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        };
        let slopes = |b: Vec<u8>| -> R<Vec<i16>> {
            let narrow = |n| i16::try_from(n).or_else(|_| bad("a sheet's slope"));
            numbers(b).into_iter().map(narrow).collect()
        };
        let (points, cells) = (POINTS * POINTS, CELLS * CELLS);
        let heights = numbers(bytes(4, points * 4)?);
        let (slope_x, slope_z) = (
            slopes(bytes(5, points * 4)?)?,
            slopes(bytes(6, points * 4)?)?,
        );
        let steepest = bytes(7, points)?;
        let lowest = numbers(bytes(8, cells * 4)?);
        let above = numbers(bytes(9, cells * 4)?);
        let classes = bytes(10, cells)?;
        let (Some(Value::Array(named)), true) = (m.remove(&11), m.is_empty()) else {
            return bad("a sheet's squares");
        };
        let squares = named
            .iter()
            .map(|q| {
                let Value::Array(q) = q else { return None };
                let [x, z, Value::Bytes(h), Value::Uint(bytes), Value::Uint(miss)] = q.as_slice()
                else {
                    return None;
                };
                Some(Square {
                    at: (blocks::number(x)?, blocks::number(z)?),
                    hash: Hash::from_bytes(h)?,
                    bytes: *bytes,
                    miss: u32::try_from(*miss).ok()?,
                })
                .filter(|q| sheet_of(q.at) == at)
            })
            .collect::<Option<Vec<_>>>();
        let Some(squares) = squares else {
            return bad("a sheet names a square that is not its own");
        };
        Ok(Sheet {
            at,
            heights,
            slope_x,
            slope_z,
            steepest,
            highest: lowest
                .iter()
                .zip(above)
                .map(|(l, a)| l.wrapping_add(a))
                .collect(),
            lowest,
            classes,
            squares,
        })
    }
}

/// The sheet a square lies in.
pub fn sheet_of(square: At) -> At {
    (square.0.div_euclid(SQUARES), square.1.div_euclid(SQUARES))
}

/// The tiles of a file that a sheet names by `hash` as the square at `at` of the ground `id`, `[tx, tz, heights,
/// classes]` each; refused when it is not that.
pub fn read_square(id: Id, at: At, hash: &[u8], file: &[u8]) -> R<Vec<Value>> {
    if Hash::of(Purpose::StatePublic, file).to_bytes() != hash {
        return bad("a square does not hash to its name");
    }
    let Ok(v) = decode(file).map(|d| d.value) else {
        return bad("a square is not a record");
    };
    let rows = blocks::rows_of(ground(id), at, v)?;
    if rows.iter().any(|r| tile(r).is_none()) {
        return bad("a square's row is not a tile");
    }
    Ok(rows)
}

/// Whether `file` is the sheet or the square that `hash` names.
pub fn is_named(hash: &[u8], file: &[u8]) -> bool {
    [Purpose::Sheet, Purpose::StatePublic]
        .into_iter()
        .any(|p| Hash::of(p, file).to_bytes() == hash)
}

fn ground(id: Id) -> Of {
    Of {
        id,
        audience: Audience::Everyone,
        field: TILES,
    }
}

// --- A writer's ground -------------------------------------------------------------------------------------------------

/// A file and its name.
pub type File = (Hash, Vec<u8>);

/// The ground's files as a stream's writer keeps them: after an edit only the tiles, squares and sheets it changed are
/// worked out again.
#[derive(Default)]
pub struct Far {
    /// The ground, and its fields when they were last given.
    last: Option<(Id, Arc<Fields>)>,
    tiles: BTreeMap<At, Given>,
    /// Each square: where its rows stand in the field, and its file.
    squares: BTreeMap<At, (Vec<u64>, Square)>,
    sheets: BTreeMap<At, (Hash, u64)>,
    /// The files not taken yet.
    new: Vec<File>,
}

impl Far {
    /// What the stream's state holds in place of the tiles of the ground `id`, whose fields are `fields`; none when they
    /// are given as they are. The files it names that no call named before wait to be taken ([`Far::take`]).
    pub fn field(&mut self, id: Id, fields: &Arc<Fields>, begun: bool) -> R<Option<Value>> {
        let same = |(of, last): &(Id, Arc<Fields>)| *of == id && Arc::ptr_eq(last, fields);
        if !self.last.as_ref().is_some_and(same) {
            let Some(at) = squares(fields, begun) else {
                *self = Far::default();
                return Ok(None);
            };
            self.look(id, fields, &at)?;
            self.last = Some((id, Arc::clone(fields)));
        }
        let sheets = self.sheets.iter().map(|(at, (hash, bytes))| {
            Value::Array(vec![
                crate::hash::int(at.0),
                crate::hash::int(at.1),
                hash.to_value(),
                Value::Uint(*bytes),
            ])
        });
        Ok(Some(Value::Map(BTreeMap::from([
            (1, Value::Uint(FORM)),
            (2, Value::Array(sheets.collect())),
            (3, self.box_m()),
        ]))))
    }

    /// The box the tiles cover, `[x0, z0, x1, z1]` m: a page knows how far the ground goes before it has a sheet.
    fn box_m(&self) -> Value {
        let ends = |of: fn(&At) -> i64| {
            let (low, high) = (
                self.tiles.keys().map(of).min(),
                self.tiles.keys().map(of).max(),
            );
            [
                low.unwrap_or(0) * TILE_M,
                high.map_or(0, |t| t + 1) * TILE_M,
            ]
        };
        let ([x0, x1], [z0, z1]) = (ends(|t| t.0), ends(|t| t.1));
        Value::Array([x0, z0, x1, z1].map(crate::hash::int).into())
    }

    /// The files named since the last take, to be on disk before anything that names them.
    pub fn take(&mut self) -> Vec<File> {
        std::mem::take(&mut self.new)
    }

    /// Every file that the ground as it was last given names.
    pub fn named(&self) -> BTreeSet<Hash> {
        let sheets = self.sheets.values().map(|(h, _)| *h);
        sheets
            .chain(self.squares.values().map(|(_, q)| q.hash))
            .collect()
    }

    fn look(&mut self, id: Id, fields: &Fields, at: &[At]) -> R<()> {
        let Some(Value::Array(rows)) = fields.get(&TILES) else {
            return bad("a ground without tiles");
        };
        let was = self.last.take().filter(|(of, _)| *of == id);
        if was.is_none() {
            *self = Far::default();
        }
        // The rows as they were, by place, to be compared.
        let old: BTreeMap<At, &Value> = match was.as_ref().and_then(|(_, f)| f.get(&TILES)) {
            Some(Value::Array(rows)) => rows
                .iter()
                .filter_map(|r| tile(r).map(|(at, ..)| (at, r)))
                .collect(),
            _ => BTreeMap::new(),
        };
        let mut places: BTreeMap<At, Vec<u64>> = BTreeMap::new();
        let mut now = BTreeSet::new();
        let (mut squares, mut sheets) = (BTreeSet::new(), BTreeSet::new());
        for (i, (row, square)) in rows.iter().zip(at).enumerate() {
            places.entry(*square).or_default().push(i as u64);
            let Some((at, heights, classes)) = tile(row) else {
                return bad("a ground's row is not a tile");
            };
            now.insert(at);
            if old.get(&at) == Some(&row) && self.tiles.contains_key(&at) {
                continue;
            }
            squares.insert(*square);
            let given = Given::of(heights, classes);
            if self.tiles.get(&at) != Some(&given) {
                sheets.extend(sheets_at(at));
                self.tiles.insert(at, given);
            }
        }
        let gone: Vec<At> = self
            .tiles
            .keys()
            .filter(|t| !now.contains(t))
            .copied()
            .collect();
        for t in gone {
            self.tiles.remove(&t);
            sheets.extend(sheets_at(t));
            squares.insert((t.0.div_euclid(blocks::SIDE), t.1.div_euclid(blocks::SIDE)));
        }
        self.squares.retain(|at, _| places.contains_key(at));
        for (at, places) in places {
            if !squares.contains(&at) && self.squares.get(&at).is_some_and(|(p, _)| *p == places) {
                continue;
            }
            squares.insert(at);
            let (hash, file) = blocks::block(ground(id), rows, &places)?;
            let miss = (0..blocks::SIDE * blocks::SIDE)
                .filter_map(|k| {
                    let (x, z) = (k % blocks::SIDE, k / blocks::SIDE);
                    let t = (at.0 * blocks::SIDE + x, at.1 * blocks::SIDE + z);
                    self.tiles.get(&t)
                })
                .flat_map(|g| g.cells.iter().map(|c| c.miss))
                .max()
                .unwrap_or(0);
            let square = Square {
                at,
                hash,
                bytes: file.len() as u64,
                miss,
            };
            self.squares.insert(at, (places, square));
            self.new.push((hash, file));
        }
        sheets.extend(squares.iter().map(|at| sheet_of(*at)));
        for at in sheets {
            let named: Vec<Square> = self
                .squares
                .values()
                .filter(|(_, q)| sheet_of(q.at) == at)
                .map(|(_, q)| q.clone())
                .collect();
            // One with no ground of its own has none at its edge either that another sheet does not hold.
            if named.is_empty() {
                self.sheets.remove(&at);
                continue;
            }
            let file = Sheet::of(at, &self.tiles, named).file()?;
            let hash = Hash::of(Purpose::Sheet, &file);
            if self.sheets.get(&at).is_none_or(|(h, _)| *h != hash) {
                self.sheets.insert(at, (hash, file.len() as u64));
                self.new.push((hash, file));
            }
        }
        Ok(())
    }
}

/// The sheets a tile gives points or cells to: its own, and those whose edge it touches.
fn sheets_at(tile: At) -> impl Iterator<Item = At> {
    let one = |t: i64| {
        [
            (t - 1).div_euclid(TILES_ACROSS),
            t.div_euclid(TILES_ACROSS),
            (t + 1).div_euclid(TILES_ACROSS),
        ]
    };
    one(tile.0)
        .into_iter()
        .flat_map(move |x| one(tile.1).into_iter().map(move |z| (x, z)))
}
