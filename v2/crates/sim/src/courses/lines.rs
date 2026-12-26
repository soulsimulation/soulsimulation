//! A line (#10182): a ride whose stops lie apart in the world, so the whole thing goes from stop to stop with its riders.
//!
//! One rule for every kind whose entry's `ride` section has a `line`, whatever it is: a bus on a road, a train on its
//! rails, a ferry on a river. The entry says what kinds of way it goes along, what kinds of thing it calls at, how long
//! it stands and how long it waits; the world says where: the line is laid from what stands there ([`lay`]).
//!
//! - **Its way** is the drawn middle line of the place it stands on (`along`), followed in the order of its points, its
//!   corners rounded to the thing's turning circle and never farther off the drawn line than the way's own width leaves
//!   room for, but for a corner too sharp for that. A line that does not return needs a way that comes back to where it
//!   begins; one that returns goes round there too, and on a way with ends to its end and back again without turning round.
//! - **Its stops** are the things it calls at that stand beside that way on the side its riders step off to. It stops with
//!   its door abreast of each. A line needs two.
//! - **Its course** is a loop through the stops ([`Course`], headed and paced by [`super::driven::course`]), dwelling at each: read
//!   from a formula, so the timetable of every stop is known ahead and nothing is written while it goes. There and back
//!   is a loop too: each stop between the ends is passed twice.
//! - **A wait changes when it is somewhere, never where.** A line that waits stands on its course with its own clock
//!   stopped ([`Course::clocked`]); every later time moves by the wait. It never hurries to make one up, so it is never
//!   at a stop earlier than it said, and never leaves one earlier.
//! - **Whom it waits for** ([`Line::due`]): a body on its way into or out of one of its places, for as long as that
//!   takes, and one walking to a place it was given, for [`Section::waits`] at a stop at most.
//! - **Who drives it** (`driver`, #10926): one whose entry names the place it is driven from goes only while somebody sits
//!   there. With nobody there it stands at its stop, its clock stopped, for as long as that lasts; between two stops it
//!   goes on to the next and stands there. One whose entry names none goes by itself.
//!
//! - **Several, one behind the other** ([`Car`]): what the first one's entry says it hauls and stands coupled behind it on
//!   its way goes with it, each on a course of its own that is the first one's so far behind along the way, and keeps its
//!   place there to a hand's breadth on a hill and exactly at every stop. Its riders are the line's as the first one's
//!   are.
//!
//! What cannot be laid is refused by name and the thing stays what it was, standing. Integers only (µm, µs,
//! millidegrees), so every machine lays the same line.

use replica::arrange::yaw_toward;
use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::schedule::course::{FULL_RATE, Way, turn};
use replica::time::Micros;

use super::driven::{self, BRAKE, Make, Pose, SIDEWAYS, Swept, axes, len, put, sq};
use super::{Course, Shape, Station, Table};
use crate::activity::carry::overlap;
use crate::ground::scene::{STRIDE, Solid, Xz};
use crate::links::boarding::CROSSING;

type R<T> = Result<T, Refusal>;

/// Why a line cannot be laid, by name.
pub const NO_WAY: &str = "line-no-way";
pub const NOT_ROUND: &str = "line-way-not-round";
pub const TOO_TIGHT: &str = "line-bend-too-tight";
pub const FEW_STOPS: &str = "line-few-stops";
pub const STOPS_NEAR: &str = "line-stops-too-near";
pub const OFF_WAY: &str = "line-off-its-way";

/// How far beside the thing a stop may stand and still be one of its line's, µm: a pavement's width and a shelter's
/// depth. One farther off belongs to another way.
pub const BESIDE: i64 = 4_000_000;
/// How far off its way the thing may stand when its line begins, µm: it is drawn onto its way there and then, so no
/// farther than a creator's hand is off.
pub const OFF: i64 = 3_000_000;
/// How near the two ends of a way are when it comes back to where it begins, µm.
pub const MEET: i64 = 1_000_000;
/// How near the next one behind stands to be hauled, µm between the two: what a coupling and a creator's hand leave.
pub const COUPLES: i64 = 1_000_000;
/// The pieces a bend is laid in, millidegrees of turn: as a driven thing's ([`super::driven`]).
const PIECE: i64 = 11_250;
/// How far off its circle a piece of a bend may lie, µm: a wide bend is laid in more pieces.
const CHORD: i64 = 100_000;
/// How long a line may stand between two stops, because something is in its way, before its riders may get off there, µs:
/// long enough that somebody who only crosses its way is through, short enough that nobody is shut in.
pub const STANDS: Micros = 20_000_000;
const PPM: i128 = 1_000_000;

/// What an entry's `ride` section says of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// The kinds of place it goes along and of thing it calls at, by entry name.
    pub along: Vec<String>,
    pub calls_at: Vec<String>,
    /// The kinds of thing it takes with it where they stand coupled behind it; none for most.
    pub hauls: Vec<String>,
    /// The number of the place it is driven from: it goes only while somebody sits there. None: it goes by itself.
    pub driver: Option<u64>,
    /// How long it stands at each stop, and how long at most it waits there for one who is on the way to it, µs.
    pub stands: Micros,
    pub waits: Micros,
    /// Whether it goes to its way's end and back again, where its way has ends.
    pub returns: bool,
    /// Its speed, µm a second, and its turning circle's radius, µm, where its entry says one.
    pub speed: i64,
    pub turn: Option<i64>,
}

impl Section {
    /// The line of the entry `entry`; `None` when it has none or it is not well formed.
    pub fn of(entry: &Json) -> Option<Section> {
        let ride = entry.get("ride")?;
        let line = ride.get("line")?;
        let int = |v: Option<&Json>| match v {
            Some(Json::Int(n)) => i64::try_from(*n).ok()?.checked_mul(1000),
            _ => None,
        };
        let names = |v: Option<&Json>| -> Option<Vec<String>> {
            let v: Vec<String> = v?
                .arr()?
                .iter()
                .filter_map(Json::str)
                .map(str::to_owned)
                .collect();
            (!v.is_empty()).then_some(v)
        };
        // A place its entry has not, or that no body takes, is none anybody could drive it from.
        let driver = match line.get("driver") {
            None => None,
            Some(name) => {
                let slots = entry.get("slots").and_then(Json::obj)?;
                let mut places = (1u64..)
                    .zip(slots)
                    .filter(|(_, (_, s))| s.get("admits").and_then(Json::str) == Some("body"));
                Some(places.find(|(_, (k, _))| Some(k.as_str()) == name.str())?.0)
            }
        };
        let s = Section {
            along: names(line.get("along"))?,
            calls_at: names(line.get("calls_at"))?,
            hauls: names(line.get("hauls")).unwrap_or_default(),
            driver,
            stands: int(line.get("stands_ms"))?,
            waits: int(line.get("waits_ms"))?,
            returns: matches!(ride.get("returns"), Some(Json::Bool(true))),
            speed: int(ride.get("speed_mm_s"))?,
            turn: int(ride.get("turn_mm")),
        };
        // It stands long enough for a rider to cross to it or from it.
        (s.stands > 2 * CROSSING && s.waits >= 0 && s.speed > 0).then_some(s)
    }
}

/// A place's drawn middle line, in the ground's frame, µm, and its width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub line: Vec<Xz>,
    pub width: i64,
}

/// One call of a line's lap: the station of its course it stands at, and which of the stops it was laid from that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    pub station: usize,
    pub stop: usize,
}

/// A thing of a line, or one that may be: what it is, where it stands, and where the riders of each of its places step
/// off to, in its own frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Car {
    pub make: Make,
    pub at: Pose,
    pub doors: Vec<Xz>,
}

/// One hauled behind the first: which of the things asked about it is, its own course, whose times are the first one's,
/// and the station of it it stands at at each of the line's calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    pub car: usize,
    pub course: Course,
    pub stations: Vec<usize>,
}

/// A line as laid: its course, whose own time begins as it comes to its first call, its calls in the order it makes
/// them, and what it hauls, the nearest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    pub course: Course,
    pub calls: Vec<Call>,
    pub behind: Vec<Behind>,
}

impl Laid {
    /// The courses of what it hauls while the first one is on `course`: begun with it, on the same clock.
    pub fn follow(&self, course: &Course) -> Vec<Course> {
        let one = |b: &Behind| {
            let mut c = b.course.clone();
            c.t0 = course.t0;
            c.going.clock = course.going.clock;
            c
        };
        self.behind.iter().map(one).collect()
    }
}

fn refuse<T>(name: &'static str, detail: String) -> R<T> {
    Err(Refusal { name, detail })
}

fn metres(p: Xz) -> String {
    let m = |v: i64| format!("{}.{:02}", v / 1_000_000, (v % 1_000_000).abs() / 10_000);
    format!("[{}, {}]", m(p[0]), m(p[1]))
}

fn minus(a: Xz, b: Xz) -> Xz {
    [a[0] - b[0], a[1] - b[1]]
}

/// How far `p` is from the piece from `a` to `b`, and where on that piece it is nearest: how far from `a`, µm.
fn off_piece(a: Xz, b: Xz, p: Xz) -> (i64, i64) {
    let (d, q) = (minus(b, a), minus(p, a));
    let l = sq(d[0]) + sq(d[1]);
    if l == 0 {
        return (len(q), 0);
    }
    let dot = i128::from(q[0]) * i128::from(d[0]) + i128::from(q[1]) * i128::from(d[1]);
    let into = dot.clamp(0, l);
    let on = [0, 1].map(|i: usize| (i128::from(d[i]) * into / l) as i64);
    (len(minus(q, on)), len(on))
}

/// How far `p` is from `line`, µm; from its one point where it has no more.
pub fn off(line: &[Xz], p: Xz) -> i64 {
    let ends = line.last().map(|q| len(minus(p, *q)));
    let pieces = line.windows(2).map(|w| off_piece(w[0], w[1], p).0);
    pieces.chain(ends).min().unwrap_or(i64::MAX)
}

/// Whether a thing that stands at `p` goes along `line` from its end to its beginning: of the pieces about as near as the
/// nearest, the one most nearly along the thing goes the other way than it faces.
fn against(line: &[Xz], p: Pose) -> bool {
    let near = off(line, p.at) + MEET;
    let about = line
        .windows(2)
        .filter(|w| w[0] != w[1] && off_piece(w[0], w[1], p.at).0 <= near)
        .map(|w| yaw_toward(w[1][0] - w[0][0], w[1][1] - w[0][1], 0).unwrap_or(0));
    let by = about.map(|y| turn(y, p.yaw).abs());
    by.max_by_key(|t| ((t - 90_000).abs(), *t <= 90_000))
        .is_some_and(|t| t > 90_000)
}

/// The way a thing that turns on a circle of `radius` takes along `drawn`, its corners rounded, from its beginning to its
/// end; round again to its beginning where `round`. `room`: how far off the drawn line it may cut a corner, µm, where its
/// own circle leaves it the choice.
fn rounded(drawn: &[Xz], round: bool, radius: i64, room: i64) -> R<Vec<Pose>> {
    let mut points: Vec<Xz> = Vec::new();
    for &p in drawn {
        if points.last().is_none_or(|q| len(minus(p, *q)) >= 1_000) {
            points.push(p);
        }
    }
    let meets = points.len() > 2
        && points
            .first()
            .zip(points.last())
            .is_some_and(|(a, b)| len(minus(*a, *b)) <= MEET);
    if round {
        if !meets {
            return refuse(
                NOT_ROUND,
                "the way does not come back to where it begins, and this line does not return along it".into(),
            );
        }
        points.pop();
    }
    let n = points.len();
    if n < 2 || (round && n < 3) {
        return refuse(NO_WAY, "the way has no length".into());
    }
    // The straight pieces, each with its length and its heading.
    let pieces = if round { n } else { n - 1 };
    let mut far = Vec::with_capacity(pieces);
    let mut yaw = Vec::with_capacity(pieces);
    for k in 0..pieces {
        let d = minus(points[(k + 1) % n], points[k]);
        far.push(len(d));
        yaw.push(yaw_toward(d[0], d[1], 0).unwrap_or(0));
    }
    // At each point, the piece that comes to it and the one that leaves it; none at the ends of a way with ends.
    let corner = |k: usize| -> Option<(usize, usize)> {
        if round {
            Some(((k + pieces - 1) % pieces, k))
        } else {
            (k > 0 && k < n - 1).then(|| (k - 1, k))
        }
    };
    // How far before a corner a circle of `r` begins, over `r`, millionths: the tangent of half the turn.
    let half = |a: i64, b: i64| -> Option<i128> {
        let ([ra, fa], [rb, fb]) = (axes(a), axes(b));
        let on = i128::from(len([fa[0] + fb[0], fa[1] + fb[1]]));
        let off = i128::from(len(minus(ra, rb)));
        // A way that turns back on itself has no circle.
        (on * 100 > off).then(|| off * PPM / on)
    };
    let mut slope = vec![0i128; n];
    let mut need = vec![0i64; n];
    for k in 0..n {
        let Some((a, b)) = corner(k) else { continue };
        let Some(s) = half(yaw[a], yaw[b]) else {
            return refuse(
                TOO_TIGHT,
                format!("the way turns back on itself at {}", metres(points[k])),
            );
        };
        slope[k] = s;
        need[k] = (i128::from(radius) * s / PPM) as i64;
    }
    let next = |k: usize| (k + 1) % n;
    let spare: Vec<i64> = (0..pieces)
        .map(|k| far[k] - need[k] - need[next(k)])
        .collect();
    if let Some(k) = spare.iter().position(|s| *s < 0) {
        let at = if need[k] >= need[next(k)] { k } else { next(k) };
        return refuse(
            TOO_TIGHT,
            format!(
                "the bend at {} has no room for a circle of {} mm",
                metres(points[at]),
                radius / 1000
            ),
        );
    }
    let mut out = Vec::new();
    for k in 0..n {
        let p = points[k];
        let Some((a, b)) = corner(k) else {
            out.push(Pose {
                at: p,
                yaw: yaw[k.min(pieces - 1)],
            });
            continue;
        };
        let by = turn(yaw[a], yaw[b]);
        if slope[k] == 0 || by == 0 {
            out.push(Pose { at: p, yaw: yaw[b] });
            continue;
        }
        // As wide a bend as the pieces beside it leave room for, cutting the corner no more than the way is wide; never
        // tighter than its own circle.
        let s = slope[k];
        let most = need[k] + spare[a].min(spare[b]) / 2;
        let widest = i128::from(most) * PPM / s;
        let over = (PPM * PPM + s * s).isqrt() - PPM;
        let cut = if over == 0 {
            widest
        } else {
            i128::from(room.max(0)) * PPM / over
        };
        let r = widest.min(cut).max(i128::from(radius)) as i64;
        let before = (i128::from(r) * s / PPM) as i64;
        let (from, [x, _]) = (put(p, axes(yaw[a]), [0, -before]), axes(yaw[a]));
        let to = put(p, axes(yaw[b]), [0, before]);
        // It circles a point off its own +x where its yaw grows, else one off its -x.
        let side = if by > 0 { r } else { -r };
        // A piece that turns by `a` radians lies `r a² / 8` off its circle.
        let per_radian = (i128::from(r) * PPM / i128::from(8 * CHORD)).isqrt();
        let fine = (i128::from(by.abs()) * 17_453 * per_radian / 1_000_000_000_000) as i64 + 1;
        let steps = ((by.abs() + PIECE - 1) / PIECE).max(fine);
        out.push(Pose {
            at: from,
            yaw: yaw[a],
        });
        for j in 1..steps {
            let y = (yaw[a] + by * j / steps).rem_euclid(360_000);
            let [now, _] = axes(y);
            let on = |i: usize| ((i128::from(x[i] - now[i]) * i128::from(side)) >> 20) as i64;
            out.push(Pose {
                at: [from[0] + on(0), from[1] + on(1)],
                yaw: y,
            });
        }
        out.push(Pose {
            at: to,
            yaw: yaw[b],
        });
    }
    if round {
        let first = out[0];
        out.push(first);
    }
    Ok(out)
}

/// A way as poses, with how far along it each is.
struct Along {
    poses: Vec<Pose>,
    at: Vec<i64>,
}

/// Where a point lies beside a way: how far along it the nearest pose is, how far off, and whether that is on the side of
/// the +x of a thing that goes there.
#[derive(Clone, Copy, Debug)]
struct Beside {
    along: i64,
    off: i64,
    plus_x: bool,
}

impl Along {
    fn new(poses: Vec<Pose>) -> Along {
        let mut at = vec![0];
        for w in poses.windows(2) {
            at.push(at[at.len() - 1] + len(minus(w[1].at, w[0].at)));
        }
        Along { poses, at }
    }

    fn whole(&self) -> i64 {
        *self.at.last().unwrap_or(&0)
    }

    /// The pose `far` along it.
    fn pose(&self, far: i64) -> Pose {
        let far = far.clamp(0, self.whole());
        let k = self
            .at
            .partition_point(|a| *a <= far)
            .clamp(1, self.at.len() - 1)
            - 1;
        let (a, b) = (self.poses[k], self.poses[k + 1]);
        let (into, dur) = (
            i128::from(far - self.at[k]),
            i128::from((self.at[k + 1] - self.at[k]).max(1)),
        );
        let part = |a: i64, d: i64| a + (i128::from(d) * into / dur) as i64;
        Pose {
            at: [
                part(a.at[0], b.at[0] - a.at[0]),
                part(a.at[1], b.at[1] - a.at[1]),
            ],
            yaw: part(a.yaw, turn(a.yaw, b.yaw)).rem_euclid(360_000),
        }
    }

    /// How far along it a thing that stands at `p` is, each time the way comes by there, and whether it faces back; the
    /// nearest first. None of one that stands off it.
    fn finds(&self, p: Pose) -> Vec<(i64, bool)> {
        let mut on = self.beside(p.at);
        on.retain(|b| b.off <= OFF);
        on.sort_by_key(|b| (b.off, b.along));
        let faces = |b: &Beside| turn(self.pose(b.along).yaw, p.yaw).abs() > 90_000;
        on.iter().map(|b| (b.along, faces(b))).collect()
    }

    /// What its tightest bend allows of `speed`, µm/s.
    fn bends(&self, speed: i64) -> i64 {
        let v = |w: &[Pose]| {
            let by = turn(w[0].yaw, w[1].yaw).abs();
            let far = len(minus(w[1].at, w[0].at));
            let v2 = i128::from(SIDEWAYS) * i128::from(far) * 57_295_780
                / (i128::from(by.max(1)) * 1000);
            (by > 0 && far > 0).then(|| v2.isqrt() as i64)
        };
        self.poses
            .windows(2)
            .filter_map(v)
            .min()
            .unwrap_or(speed)
            .min(speed)
    }

    /// The poses from `from` along it to `to`, both among them.
    fn cut(&self, from: i64, to: i64) -> Vec<Pose> {
        let mut out = vec![self.pose(from)];
        let inner = self.at.iter().zip(&self.poses);
        out.extend(
            inner
                .filter(|(a, _)| **a > from && **a < to)
                .map(|(_, p)| *p),
        );
        out.push(self.pose(to));
        out
    }

    /// Each place along it where `p` lies nearest to it of the places about, one for each time the way comes by.
    fn beside(&self, p: Xz) -> Vec<Beside> {
        let near: Vec<Beside> = (0..self.poses.len() - 1)
            .map(|k| {
                let (a, d) = (
                    self.poses[k].at,
                    minus(self.poses[k + 1].at, self.poses[k].at),
                );
                let q = minus(p, a);
                let l = sq(d[0]) + sq(d[1]);
                let dot = i128::from(q[0]) * i128::from(d[0]) + i128::from(q[1]) * i128::from(d[1]);
                let into = if l == 0 { 0 } else { dot.clamp(0, l) };
                let on = |i: usize| {
                    if l == 0 {
                        0
                    } else {
                        (i128::from(d[i]) * into / l) as i64
                    }
                };
                let off = minus(q, [on(0), on(1)]);
                let [x, _] = axes(self.poses[k].yaw);
                let side =
                    i128::from(off[0]) * i128::from(x[0]) + i128::from(off[1]) * i128::from(x[1]);
                Beside {
                    along: self.at[k] + len([on(0), on(1)]),
                    off: len(off),
                    plus_x: side > 0,
                }
            })
            .collect();
        // One nearer than the pieces beside it.
        (0..near.len())
            .filter(|&k| {
                (k == 0 || near[k].off < near[k - 1].off)
                    && (k + 1 == near.len() || near[k].off <= near[k + 1].off)
            })
            .map(|k| near[k])
            .collect()
    }
}

/// One of what a line hauls, as it is laid: how far behind the first along the way, whether it stands turned round, and
/// its course so far.
struct Hauled {
    by: i64,
    back: bool,
    behind: Behind,
}

/// Which of `cars` stand coupled behind the first on `along`, the nearest first. `whole`: how long a way that goes round
/// is.
fn coupled(cars: &[Car], along: &Along, whole: Option<i64>) -> Vec<(usize, i64, bool)> {
    let ends = |m: &Make, back: bool| {
        let [front, rear] = [m.half[1] + m.middle[1], m.half[1] - m.middle[1]];
        if back { [rear, front] } else { [front, rear] }
    };
    let first = cars
        .first()
        .and_then(|c| along.finds(c.at).into_iter().find(|(_, back)| !back));
    let Some((first, _)) = first else {
        return Vec::new();
    };
    let mut near: Vec<(i64, usize, bool)> = Vec::new();
    for (k, c) in cars.iter().enumerate().skip(1) {
        let on = along.finds(c.at).into_iter();
        near.extend(on.map(|(at, back)| {
            (
                whole.map_or(first - at, |w| (first - at).rem_euclid(w)),
                k,
                back,
            )
        }));
    }
    near.sort_unstable();
    let mut rear = ends(&cars[0].make, false)[1];
    let mut out: Vec<(usize, i64, bool)> = Vec::new();
    // Each next one is the one whose front is at the rear of the last.
    while let Some(&(by, k, back)) = near.iter().find(|&&(by, k, back)| {
        let front = ends(&cars[k].make, back)[0];
        by > 0 && (by - front - rear).abs() <= COUPLES && out.iter().all(|o| o.0 != k)
    }) {
        rear = by + ends(&cars[k].make, back)[1];
        out.push((k, by, back));
    }
    out
}

/// How far along its way the first one is at each station of a part of its course that goes from `from` to `to`.
fn passed(part: &Course, from: i64, to: i64) -> Vec<i64> {
    let mut at = vec![from];
    for w in part.stations.windows(2) {
        let far = len([w[1].at.x - w[0].at.x, w[1].at.z - w[0].at.z]);
        at.push(at[at.len() - 1] + if to < from { -far } else { far });
    }
    if let Some(last) = at.last_mut() {
        *last = to;
    }
    at
}

/// The part of the course of one `by` behind the first while the first goes `part`, being `at` along the way at its
/// stations: at the same speed at the same time, through the way's own bends. Round again on a way of length `whole`.
fn trails(
    part: &Course,
    at: &[i64],
    along: &Along,
    whole: Option<i64>,
    by: i64,
    y: &impl Fn(Xz) -> i64,
) -> R<Course> {
    let (Some(&from), Some(&to)) = (at.first(), at.last()) else {
        return refuse(NO_WAY, "a part with no length".into());
    };
    let (lo, hi) = (from.min(to), from.max(to));
    // Where it takes a piece of the way's bends, beside where the first changes its speed.
    let mut breaks: Vec<i64> = at.to_vec();
    for a in &along.at {
        let laps = whole.map_or(0..=0, |w| {
            (lo - a - by).div_euclid(w)..=(hi - a - by).div_euclid(w)
        });
        breaks.extend(
            laps.map(|k| a + by + k * whole.unwrap_or(0))
                .filter(|b| (lo..hi).contains(b)),
        );
    }
    breaks.sort_unstable();
    breaks.dedup_by(|b, a| *b - *a < 1_000);
    if let Some(last) = breaks.last_mut() {
        *last = hi;
    }
    if to < from {
        breaks.reverse();
    }
    // The first one's pace half way from each to the next.
    let pace = |k: usize| {
        let half = (breaks[k] + breaks[(k + 1).min(breaks.len() - 1)]) / 2;
        let j = match to < from {
            true => at.partition_point(|a| *a >= half),
            false => at.partition_point(|a| *a <= half),
        };
        part.going.ways[j.clamp(1, at.len() - 1) - 1].pace
    };
    let mut c = Course {
        stations: Vec::with_capacity(breaks.len()),
        going: Default::default(),
        ..part.clone()
    };
    for (k, b) in breaks.iter().enumerate() {
        let p = along.pose(whole.map_or(b - by, |w| (b - by).rem_euclid(w)));
        c.stations.push(Station {
            at: Vec3::new(p.at[0], y(p.at), p.at[1]),
            dwell: 0,
        });
        c.going.ways.push(Way {
            yaw: p.yaw,
            pace: pace(k),
        });
    }
    c.within = Micros::MAX / 8;
    c.within = c.load()?.legs.last().map_or(1, |l| l.start.max(1));
    Ok(c)
}

/// Lays the line of the first of `cars` along `way` through `stops`, over the heights `y` gives: its course and its calls,
/// and the courses of those of the others that stand coupled behind it. It goes the way it faces. Its door is the middle
/// of where its riders and theirs step off to; where that is on one side for all, its stops stand on that side. Refused by
/// name when it cannot be laid.
pub fn lay(
    section: &Section,
    cars: &[Car],
    way: &Drawn,
    stops: &[Xz],
    y: impl Fn(Xz) -> i64,
) -> R<Laid> {
    let Some(first) = cars.first() else {
        return refuse(NO_WAY, "nothing goes along it".into());
    };
    let closed = way
        .line
        .first()
        .zip(way.line.last())
        .is_some_and(|(a, b)| len(minus(*a, *b)) <= MEET);
    let round = !section.returns || (closed && way.line.len() > 3);
    let across = |c: &Car| c.make.half[0] + c.make.middle[0].abs();
    let mut line = way.line.clone();
    if against(&line, first.at) {
        line.reverse();
    }
    // What hauls others keeps to the middle of its way, as they do behind it: it rounds a corner on its own circle alone.
    let room = match section.hauls.is_empty() {
        true => way.width / 2 - across(first),
        false => 0,
    };
    let along = Along::new(rounded(&line, round, first.make.turn, room)?);
    let whole = along.whole();
    let lap = round.then_some(whole);
    let behind = coupled(cars, &along, lap);
    let (by, rear) = behind.last().map_or((0, 0), |&(k, by, back)| {
        let m = &cars[k].make;
        (
            by,
            by + m.half[1] + if back { m.middle[1] } else { -m.middle[1] },
        )
    });
    let long = (2 * first.make.half[1]).max(first.make.half[1] + first.make.middle[1] + rear);
    if by >= whole {
        return refuse(
            NO_WAY,
            format!(
                "the way is {} mm long, and it reaches {} mm back",
                whole / 1000,
                by / 1000
            ),
        );
    }
    // None of those behind takes a bend the first is out of too fast.
    let mut make = first.make.clone();
    if !behind.is_empty() {
        make.speed = along.bends(make.speed);
    }
    let mut doors = first.doors.clone();
    for &(k, by, back) in &behind {
        let turned = |[x, z]: Xz| if back { [-x, -z - by] } else { [x, z - by] };
        doors.extend(cars[k].doors.iter().map(|d| turned(*d)));
    }
    let door = doors.iter().map(|d| d[1]).sum::<i64>() / (doors.len() as i64).max(1);
    let side = |plus: bool| doors.iter().all(|d| d[0] != 0 && (d[0] > 0) == plus);
    let (plus, minus) = (side(true), side(false));
    // Each stop where the way comes by it on the side of the door, the nearest such place, with the door abreast of it.
    let widest = behind
        .iter()
        .map(|b| across(&cars[b.0]))
        .chain([across(first)])
        .max();
    let reach = widest.unwrap_or(0) + BESIDE;
    let mut calls: Vec<(i64, usize)> = Vec::new();
    for (k, &p) in stops.iter().enumerate() {
        let near = along
            .beside(p)
            .into_iter()
            .filter(|b| b.off <= reach && (plus == minus || b.plus_x == plus))
            .min_by_key(|b| (b.off, b.along));
        if let Some(b) = near {
            let at = b.along - door;
            calls.push((
                if round {
                    at.rem_euclid(whole)
                } else {
                    at.clamp(by, whole)
                },
                k,
            ));
        }
    }
    calls.sort_unstable();
    if calls.len() < 2 {
        return refuse(
            FEW_STOPS,
            format!(
                "{} of the {} stops here stand beside its way on the side of its door, within {} mm of its middle; a line needs two",
                calls.len(),
                stops.len(),
                reach / 1000
            ),
        );
    }
    let n = calls.len();
    let gap = |k: usize| {
        let (a, b) = (calls[k].0, calls[(k + 1) % n].0);
        if k + 1 < n { b - a } else { b + whole - a }
    };
    if let Some(k) = (0..if round { n } else { n - 1 }).find(|&k| gap(k) < long) {
        return refuse(
            STOPS_NEAR,
            format!(
                "two of its stops are {} mm from each other along its way: nearer than it is long",
                gap(k) / 1000
            ),
        );
    }
    // The pieces from each call to the next, in the order it makes them: from where to where along the way.
    let mut parts: Vec<(usize, Vec<Pose>, [i64; 2])> = Vec::new();
    for k in 0..n - 1 {
        let (a, b) = (calls[k].0, calls[k + 1].0);
        parts.push((calls[k].1, along.cut(a, b), [a, b]));
    }
    if round {
        let (a, b) = (calls[n - 1].0, calls[0].0);
        let mut last = along.cut(a, whole);
        last.extend(along.cut(0, b));
        parts.push((calls[n - 1].1, last, [a, whole + b]));
    } else {
        for k in (0..n - 1).rev() {
            let (a, b) = (calls[k].0, calls[k + 1].0);
            let mut back = along.cut(a, b);
            back.reverse();
            parts.push((calls[k + 1].1, back, [b, a]));
        }
    }
    let empty = Course {
        stations: Vec::new(),
        shape: Shape::Loop,
        speed: make.speed,
        t0: 0,
        within: Micros::MAX / 8,
        going: Default::default(),
    };
    let mut course = empty.clone();
    let mut hauled: Vec<Hauled> = behind
        .iter()
        .map(|&(car, by, back)| Hauled {
            by,
            back,
            behind: Behind {
                car,
                course: empty.clone(),
                stations: Vec::new(),
            },
        })
        .collect();
    let mut made = Vec::new();
    for (stop, mut poses, [from, to]) in parts {
        // Back along its way it does not turn round, and goes no slower for it: paced as if it faced the way it goes.
        let half = if to < from { 180_000 } else { 0 };
        for p in &mut poses {
            p.yaw = (p.yaw + half).rem_euclid(360_000);
        }
        let part = driven::course(&poses, &make, &y, 0)?;
        made.push(Call {
            station: course.stations.len(),
            stop,
        });
        adds(&mut course, &part, section.stands, half);
        let at = if hauled.is_empty() {
            Vec::new()
        } else {
            passed(&part, from, to)
        };
        for h in &mut hauled {
            let own = trails(&part, &at, &along, lap, h.by, &y)?;
            h.behind.stations.push(h.behind.course.stations.len());
            // It comes to the next stop at the same moment: what it is slower or faster by on its own piece of the way, a
            // few microseconds and on a hill a few milliseconds, it leaves earlier or later.
            let stands = section.stands + part.within - own.within;
            adds(
                &mut h.behind.course,
                &own,
                stands,
                if h.back { 180_000 } else { 0 },
            );
        }
    }
    // It states the time within which it always comes to a stop: no longer than a lap.
    course.within = course.load()?.period;
    for h in &mut hauled {
        h.behind.course.within = course.within;
        h.behind.course.load()?;
    }
    Ok(Laid {
        course,
        calls: made,
        behind: hauled.into_iter().map(|h| h.behind).collect(),
    })
}

/// Adds to a lap the part of it that begins with a stand of `stands` and ends at the next stop, turned by `half`.
fn adds(lap: &mut Course, part: &Course, stands: Micros, half: i64) {
    let last = part.stations.len() - 1;
    for (k, (s, w)) in part
        .stations
        .iter()
        .zip(&part.going.ways)
        .take(last)
        .enumerate()
    {
        lap.stations.push(Station {
            at: s.at,
            dwell: if k == 0 { stands } else { 0 },
        });
        lap.going.ways.push(Way {
            yaw: (w.yaw + half).rem_euclid(360_000),
            pace: w.pace,
        });
    }
}

/// Where on `table` a thing that stands at `p` is nearest to being: the course's own time there and how far off it is, µm.
/// A stop it stands within `at_stop` of is that stop, from the beginning of its dwell.
pub fn joins(table: &Table, p: Pose, at_stop: i64) -> (Micros, i64) {
    let mut best = (0, i64::MAX);
    for leg in &table.legs {
        let (a, b) = ([leg.from.x, leg.from.z], [leg.to.x, leg.to.z]);
        if leg.stop.is_some() {
            let off = len(minus(p.at, a));
            if off <= at_stop {
                return (leg.start, off);
            }
            continue;
        }
        // Facing the other way it is on another passage of the same way.
        if leg.yaw.is_some_and(|(y, _)| turn(y, p.yaw).abs() > 90_000) {
            continue;
        }
        let (d, q) = (minus(b, a), minus(p.at, a));
        let l = sq(d[0]) + sq(d[1]);
        if l == 0 {
            continue;
        }
        let dot = i128::from(q[0]) * i128::from(d[0]) + i128::from(q[1]) * i128::from(d[1]);
        let into = dot.clamp(0, l);
        let on = |i: usize| (i128::from(d[i]) * into / l) as i64;
        let off = len(minus(q, [on(0), on(1)]));
        if off < best.1 {
            best = (leg.start + (i128::from(leg.dur) * into / l) as i64, off);
        }
    }
    best
}

/// The course `laid` begun at world time `now` where the thing stands, `p`: at the stop it stands within `at_stop` of, or
/// on its way, sped up from a stand. [`OFF_WAY`] for a thing that is not on it.
pub fn begun(laid: &Laid, make: &Make, p: Pose, at_stop: i64, now: Micros) -> R<Course> {
    let table = laid.course.load()?;
    let (phase, off) = joins(&table, p, at_stop);
    if off > OFF {
        return refuse(
            OFF_WAY,
            format!("it stands {} mm off its way from stop to stop", off / 1000),
        );
    }
    let still = table.legs[table.legs.partition_point(|l| l.start <= phase) - 1]
        .stop
        .is_some();
    let mut c = laid.course.clone();
    c.t0 = now;
    c.going.clock = Some(replica::schedule::course::Clock {
        since: now,
        phase,
        from: if still { FULL_RATE } else { 0 },
        to: FULL_RATE,
        over: if still { 0 } else { slowing(make.speed) },
    });
    c.load()?;
    Ok(c)
}

/// What of `boxes`, each a thing's with the thing, stands on the ground `make` goes over in `way`: the last time of the
/// course's own before it would touch the first, and whose it is. `top`: how high the thing is, µm; `height`: the ground's.
/// A box is in its way that rises more over the ground beside it than a body strides over ([`STRIDE`]): somebody may lie
/// on a lower one than they walk round. One over its top is not.
pub fn blocked(
    make: &Make,
    way: &Swept,
    boxes: &[(Id, &Solid)],
    top: i64,
    height: impl Fn(Xz) -> i64,
) -> Option<(Micros, Id)> {
    let over = |s: &Solid| beside(s, &height).is_some_and(|y| s.y1 - y > STRIDE && s.y0 - y < top);
    let boxes: Vec<&(Id, &Solid)> = boxes.iter().filter(|(_, s)| over(s)).collect();
    if boxes.is_empty() {
        return None;
    }
    let mut last = None;
    for (t, p) in way.poses() {
        let ([x, z], [a, b], axes) = (make.middle, make.half, axes(p.yaw));
        let ring = [
            [x - a, z - b],
            [x + a, z - b],
            [x + a, z + b],
            [x - a, z + b],
        ]
        .map(|q| put(p.at, axes, q));
        if let Some((whose, _)) = boxes.iter().find(|(_, s)| overlap(&ring, &s.ring)) {
            return Some((last.unwrap_or(t), *whose));
        }
        last = Some(t);
    }
    None
}

/// The height of the ground beside box `s`, µm: the mean of `height` a hand's breadth off its four corners. Under the box
/// `height` may be the box's own top, and on a slope one corner is not the others.
fn beside(s: &Solid, height: impl Fn(Xz) -> i64) -> Option<i64> {
    const OFF: i64 = 100_000;
    let middle = [0, 1].map(|k| s.ring.iter().map(|p| p[k] / 4).sum::<i64>());
    let mut sum = 0;
    for p in &s.ring {
        let d = [p[0] - middle[0], p[1] - middle[1]];
        let far = len(d);
        if far == 0 {
            return None;
        }
        let off = |k: usize| p[k] + (i128::from(d[k]) * i128::from(OFF) / i128::from(far)) as i64;
        sum += height([off(0), off(1)]) / 4;
    }
    Some(sum)
}

/// How long braking from `speed` to a stand takes, or speeding up to it, µs.
pub fn slowing(speed: i64) -> Micros {
    (i128::from(speed) * PPM / i128::from(BRAKE)) as i64
}

/// Who keeps a line at its stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boarding {
    /// Nobody.
    None,
    /// This body is on its way into or out of one of its places: waited for as long as it takes.
    Crossing(Id),
    /// This body walks to a place it was given: waited for as long as the line's entry says.
    Coming(Id),
}

/// What a line does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// It has come to call `k`: it is put down there, its places are where it stands.
    Arrives(usize),
    /// It has left; its next call is `k`.
    Leaves(usize),
    /// It waits for this body.
    Waits(Id),
    /// Nobody drives it: it stands here until somebody does.
    Stands,
    /// It waits no longer.
    Goes,
}

/// A line under way: what the world keeps of it between ticks. All of it can be read again from the thing's course and
/// what it publishes, so a restart finds it as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub calls: Vec<Call>,
    /// The call it stands at, put down there.
    pub at: Option<usize>,
    /// Whom it waits for at this stop, and whether that one still walks to it.
    pub waiting: Option<Id>,
    pub walks: bool,
    /// Until when it waits at this stop for one who walks to it, and takes in anybody new: set by the first it waits for
    /// there, once a stop.
    pub until: Option<Micros>,
    /// Its entry names a place it is driven from, and nobody sits there ([`Line::drives`]).
    pub alone: bool,
    /// It stands at its stop for that, its clock stopped.
    pub stands: bool,
    /// Nothing is asked of it before this world time.
    pub wake: Micros,
}

impl Line {
    pub fn new(calls: Vec<Call>) -> Line {
        Line {
            calls,
            at: None,
            waiting: None,
            walks: false,
            until: None,
            alone: false,
            stands: false,
            wake: Micros::MIN,
        }
    }

    /// Whether somebody drives it from now on, or it goes by itself: said before [`Line::due`] is asked. At a stop it is
    /// asked at once when that has changed.
    pub fn drives(&mut self, driven: bool) {
        if self.alone == driven && self.at.is_some() {
            self.wake = Micros::MIN;
        }
        self.alone = !driven;
    }

    /// Which call it makes next, standing at one or on its way, on `table` at world time `now`.
    pub fn next(&self, table: &Table, now: Micros) -> Option<usize> {
        let standing = matches!(table.stopped(now), Ok(Some(_)));
        let stops = table.next(now, None, 2);
        let station = stops.get(usize::from(standing))?.station;
        self.calls.iter().position(|c| c.station == station)
    }

    /// What it does at world time `now` on `table`, one thing a tick, a tick lasting `tick`; `waits`: how long at most it
    /// waits at a stop for walkers. `boarding` is asked only while it is about to leave, or waits. The caller writes what
    /// it does, and gives it back its course: stopped where it [`Do::Waits`] first, running where it [`Do::Goes`].
    pub fn due(
        &mut self,
        table: &Table,
        now: Micros,
        tick: Micros,
        waits: Micros,
        boarding: impl FnOnce() -> Boarding,
    ) -> Option<Do> {
        if now < self.wake {
            return None;
        }
        let Some(s) = table.stopped(now).ok().flatten() else {
            // Between its stops: nothing until it comes to the next. What stands in its way is asked where it is driven,
            // and a wait there only makes it later.
            let left = self.at.take();
            self.waiting = None;
            self.until = None;
            self.stands = false;
            let stops = table.next(now, None, 1);
            self.wake = stops.first().map_or(Micros::MAX, |s| s.arrives);
            return left.and_then(|_| self.next(table, now)).map(Do::Leaves);
        };
        let call = self.calls.iter().position(|c| c.station == s.station)?;
        if self.at != Some(call) {
            self.at = Some(call);
            self.waiting = None;
            self.until = None;
            self.stands = false;
            return Some(Do::Arrives(call));
        }
        // Nobody drives it: it stands here whoever gets on or off, and waits for them anew once somebody does.
        if self.alone {
            self.waiting = None;
            self.until = None;
            if std::mem::replace(&mut self.stands, true) {
                self.wake = Micros::MAX;
                return None;
            }
            return Some(Do::Stands);
        }
        // Somebody drives it again. How long its stop still lasts once its clock runs is not known here, and may be a moment:
        // who is getting on is asked first.
        let again = std::mem::take(&mut self.stands);
        // Its clock stands for what is before it: it leaves once that runs again, and is asked then.
        if !again && self.waiting.is_none() && table.clock.is_some_and(|c| c.to == 0) {
            return None;
        }
        // Asked from when nobody can begin to board any more: whoever is on the way to it, or begins to get off in its last
        // moments, holds it.
        let last = CROSSING + tick;
        if !again && self.waiting.is_none() && s.left > last {
            self.wake = now + (s.left - last);
            return None;
        }
        let until = self.until.unwrap_or(now.saturating_add(waits));
        let (who, walks) = match boarding() {
            Boarding::Crossing(who) => (who, false),
            Boarding::Coming(who) if now < until => (who, true),
            _ => {
                if self.waiting.take().is_some() || again {
                    return Some(Do::Goes);
                }
                return None;
            }
        };
        self.until = Some(until);
        if (self.waiting, self.walks) == (Some(who), walks) {
            return None;
        }
        (self.waiting, self.walks) = (Some(who), walks);
        Some(Do::Waits(who))
    }
}

/// How near the lines `a` and `b` come to each other, µm: 0 where they cross.
pub fn apart(a: &[Xz], b: &[Xz]) -> i64 {
    // On which side of the line through `p` and `q` the point `r` is.
    let side = |p: Xz, q: Xz, r: Xz| {
        let ([ux, uz], [vx, vz]) = (minus(q, p), minus(r, p));
        (i128::from(ux) * i128::from(vz) - i128::from(uz) * i128::from(vx)).signum()
    };
    let cross = |p: &[Xz], q: &[Xz]| {
        side(p[0], p[1], q[0]) * side(p[0], p[1], q[1]) < 0
            && side(q[0], q[1], p[0]) * side(q[0], q[1], p[1]) < 0
    };
    if a.windows(2).any(|p| b.windows(2).any(|q| cross(p, q))) {
        return 0;
    }
    let ends = (a.iter().map(|p| off(b, *p))).chain(b.iter().map(|p| off(a, *p)));
    ends.min().unwrap_or(i64::MAX)
}

/// The place of the thing at call `k` of `course`: where it is put down there.
pub fn at_call(course: &Course, call: &Call) -> (Vec3, Option<i64>) {
    let k = call.station;
    (
        course.stations[k].at,
        course.going.ways.get(k).map(|w| w.yaw),
    )
}

#[cfg(test)]
mod tests;
