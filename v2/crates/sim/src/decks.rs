//! A thing laid along a line that is walked above the ground (#11070): a bridge, a pier, a raised path. Its kind says so
//! (`geometry.deck`, [`Deck`]), and the world gives it one floor along its line: level planks, each at most
//! [`STEP_MOST`] over the one before, so a body walks them as it walks any floor (`crate::ground`). The page draws these
//! planks and reckons none of its own: this is the one place that says where they are.
//!
//! - **One band, cut across.** The line is rounded where it bends and cut every [`PLANK`] or a little more. Two planks
//!   share the two corners between them, whole mm, also in a bend, so each is stepped onto from the other.
//! - **Heights.** From bank to bank the planks lie on the line between the ends, [`END_OVER`] over the ground there, with
//!   a hump of [`Deck::rise`] in the middle, as much of it as the steps allow. One that is level over water
//!   ([`Deck::over_water`]) climbs to that height from its first end and has no bank at its other. Ground and water in the
//!   way lift the planks over them, and their neighbours as far as the steps need.
//! - **What cannot be walked is not laid** ([`Unlaid`]): an end more than [`END_MOST`] over its bank, a bend too sharp for
//!   the width.
//! - **It follows** ([`off`]): the line is the ground's, while a floor lies in its thing's frame. So a change of the line,
//!   of its width, of the thing's own place, of the ground or of a water under it each makes the floor anew.
//! - **Its own floor alone.** It is marked ([`F_LAID`]). A floor without the mark, a template's or one a creator placed,
//!   is left as it is, and so is a thing that has none and is not placed by this edit.

use crate::ground::scene::{
    F_LINE, F_LINE_WIDTH, F_PLACE_OF, F_SURFACES, FLOOR, PLACE, Scene, Terrain, Water, meets,
    ring_mm, wet, xform_to,
};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::ways::Deck;
use replica::pose::{Quat, Vec3};
use replica::tree::{Handle, NodeRef, Place, Tree};
use replica::world_model::plain;

/// The mark of a floor that the world laid along its thing's line, and lays anew as the line or the ground changes; and,
/// on a thing itself, of the boxes the world gave it along its line (`crate::borders`). There the mark is only ever
/// written or taken away together with the boxes, in one entry: the ground is read anew for the boxes, not for the mark.
pub const F_LAID: u64 = 171;

/// The most a plank lies over the one before, mm: a low step, well within what a body steps ([`crate::ground::STEP`]).
pub const STEP_MOST: i64 = 150;
/// How deep a plank is along the line, mm, at least: a body stands on each one it steps onto.
pub const PLANK: i64 = 1_000;
/// The most planks a thing is laid with.
pub const PLANKS_MOST: i64 = 500;
/// How far an end lies over its bank, mm, and how far at most where something under the planks lifts it.
pub const END_OVER: i64 = 120;
pub const END_MOST: i64 = 200;
/// How far a plank lies over the ground under its middle, and over water there, mm, at least.
const OVER_GROUND: i64 = 20;
const OVER_WATER: i64 = 100;
/// The least depth of a plank at its side, mm, on the inside of a bend.
const SIDE_LEAST: i64 = 200;
/// Half of the stretch that says which way the line goes at a point, mm.
const LOOK: i64 = 500;

pub(crate) type Xz = [i64; 2];

/// A plank: its height and its ring, mm in the ground's frame. The ring begins with the edge it is come to by.
pub type Plank = (i64, Vec<Xz>);

/// Why a thing has no deck along its line: where, mm, and what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlaid {
    /// The line is shorter than a plank, or longer than [`PLANKS_MOST`] of them, mm.
    Length(i64),
    /// It is narrower or wider than a deck may be, mm ([`Deck::WIDTH`]).
    Width(i64),
    /// It bends too sharply for its width, mm.
    Bend(Xz, i64),
    /// An end lies so far over its bank, mm.
    End(Xz, i64),
    /// One that stands up along its line (`crate::borders`) has no line, or one too long, mm, or with too many stretches.
    Border(i64, usize),
    /// The openings of such a one, whose line is so many mm long, are not as they are to be.
    Opening(i64),
    /// Its line, its place or the ground cannot be read.
    Unread(String),
}

/// `v` mm in metres, to `digits` places.
fn m(v: i64, digits: usize) -> String {
    format!("{:.digits$}", v as f64 / 1000.0)
}

fn point(p: &Xz) -> String {
    format!("({}, {}) m", m(p[0], 1), m(p[1], 1))
}

impl Unlaid {
    /// The refusal of an edit that would lay it so, for a thing called `what`.
    pub fn refusal(&self, what: &str) -> (&'static str, String) {
        match self {
            Unlaid::Length(long) => (
                "deck.length",
                format!(
                    "{what} would be {} m long, and one that is walked is {} to {} m; next: another --path",
                    m(*long, 1),
                    m(PLANK, 0),
                    m(PLANK * PLANKS_MOST, 0)
                ),
            ),
            Unlaid::Width(wide) => (
                "deck.width",
                format!(
                    "{what} would be {} m wide, and one that is walked is {} to {} m; next: another --width",
                    m(*wide, 1),
                    m(*Deck::WIDTH.start(), 1),
                    m(*Deck::WIDTH.end(), 0)
                ),
            ),
            Unlaid::Bend(p, width) => (
                "deck.bend",
                format!(
                    "{what} bends at {} more sharply than its width of {} m allows; next: longer stretches on both \
                     sides of the bend, or a smaller --width",
                    point(p),
                    m(*width, 1)
                ),
            ),
            Unlaid::End(p, over) => (
                "deck.end",
                format!(
                    "the end of {what} at {} would lie {} m over the ground there, and nobody steps onto it from more \
                     than {} m: each of its planks lies at most {} m over the one before, and all of them over the \
                     ground and the water; next: begin and end the --path on dry ground, farther from what is in the \
                     way or more nearly level",
                    point(p),
                    m(*over, 2),
                    m(END_MOST, 2),
                    m(STEP_MOST, 2)
                ),
            ),
            Unlaid::Opening(long) => (
                "border.opening",
                format!(
                    "an opening in {what} is [how far along its line the middle lies, how wide], in whole mm: its middle \
                     within the {} m of the line, 0.8 to 20 m wide, at most 64 of them",
                    m(*long, 1)
                ),
            ),
            Unlaid::Border(long, stretches) => (
                "border.length",
                format!(
                    "{what} would be {} m long in {stretches} straight stretches, and one that people walk round has a \
                     line of at least one stretch, at most {} of them and {} m; next: another --path, or two things",
                    m(*long, 1),
                    crate::borders::BOXES_MOST,
                    crate::borders::LONGEST / 1000
                ),
            ),
            Unlaid::Unread(why) => ("deck.unread", format!("{what}: {why}")),
        }
    }
}

/// `a / b` to the nearest whole, `b` above 0.
pub(crate) fn near(a: i128, b: i128) -> i64 {
    (2 * a + b).div_euclid(2 * b) as i64
}

pub(crate) fn long(a: Xz, b: Xz) -> i64 {
    let (x, z) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
    (x * x + z * z).isqrt() as i64
}

/// The point `t` of `of` along the way from `a` to `b`.
pub(crate) fn between(a: Xz, b: Xz, t: i64, of: i64) -> Xz {
    let at = |k: usize| {
        a[k] + near(
            i128::from(b[k] - a[k]) * i128::from(t),
            i128::from(of.max(1)),
        )
    };
    [at(0), at(1)]
}

/// `line` with its bends rounded, its ends where they are: each corner cut a quarter of the way along both its sides,
/// three times over.
fn rounded(line: &[Xz]) -> Vec<Xz> {
    let mut line: Vec<Xz> = line.to_vec();
    line.dedup();
    for _ in 0..3 {
        let last = line.len().saturating_sub(1);
        let mut out = Vec::with_capacity(2 * line.len());
        out.extend(line.first());
        for (k, s) in line.windows(2).enumerate() {
            if k > 0 {
                out.push(between(s[0], s[1], 1, 4));
            }
            if k + 1 < last {
                out.push(between(s[0], s[1], 3, 4));
            }
        }
        out.extend(line.last().filter(|_| last > 0));
        line = out;
    }
    line
}

/// A line that is gone along by its length, mm.
struct Along {
    line: Vec<Xz>,
    /// How far along each point is.
    at: Vec<i64>,
}

impl Along {
    fn of(line: Vec<Xz>) -> Along {
        let mut at = vec![0];
        for s in line.windows(2) {
            at.push(at[at.len() - 1] + long(s[0], s[1]));
        }
        Along { line, at }
    }

    fn long(&self) -> i64 {
        self.at.last().copied().unwrap_or(0)
    }

    fn point(&self, q: i64) -> Xz {
        let last = self.line.len() - 1;
        let k = self.at.partition_point(|&s| s < q).clamp(1, last);
        let (from, to) = (self.at[k - 1], self.at[k]);
        between(self.line[k - 1], self.line[k], q - from, to - from)
    }

    /// The way it goes at `q`: a step along it, not of length one.
    fn way(&self, q: i64) -> Xz {
        let (a, b) = (
            self.point((q - LOOK).max(0)),
            self.point((q + LOOK).min(self.long())),
        );
        [b[0] - a[0], b[1] - a[1]]
    }
}

/// `way` made `of` mm long.
fn stretched(way: Xz, of: i64) -> Xz {
    let l = i128::from(long([0, 0], way).max(1));
    way.map(|v| near(i128::from(v) * i128::from(of), l))
}

/// The two points `half` to the left and to the right of `p`, looking along `way`.
pub(crate) fn sides(p: Xz, way: Xz, half: i64) -> [Xz; 2] {
    let [x, z] = stretched(way, half);
    [[p[0] - z, p[1] + x], [p[0] + z, p[1] - x]]
}

/// What lies under a deck, mm: the ground's height at a point, and the level of a water there.
pub trait Under {
    fn ground(&self, at: Xz) -> i64;
    fn water(&self, at: Xz) -> Option<i64>;
}

/// The planks of a thing laid along `line` with `deck`, `width` wide where its own line says so, over what is `under` it
/// (the module's notes).
pub fn planks(
    deck: &Deck,
    line: &[Xz],
    width: Option<i64>,
    under: &dyn Under,
) -> Result<Vec<Plank>, Unlaid> {
    let along = Along::of(rounded(line));
    let (total, width) = (along.long(), width.unwrap_or(deck.width));
    if !Deck::WIDTH.contains(&width) {
        return Err(Unlaid::Width(width));
    }
    let n = total / PLANK;
    if along.line.len() < 2 || !(1..=PLANKS_MOST).contains(&n) {
        return Err(Unlaid::Length(total));
    }
    let far = |i: i64| total * i / n;
    let cuts: Vec<[Xz; 2]> = (0..=n)
        .map(|i| sides(along.point(far(i)), along.way(far(i)), width / 2))
        .collect();
    let mut rings: Vec<Vec<Xz>> = Vec::with_capacity(cuts.len());
    for (i, c) in (0..).zip(cuts.windows(2)) {
        let (from, to) = (along.point(far(i)), along.point(far(i + 1)));
        let way = [i128::from(to[0] - from[0]), i128::from(to[1] - from[1])];
        let deep = |s: usize| {
            let (a, b) = (c[0][s], c[1][s]);
            let on = i128::from(b[0] - a[0]) * way[0] + i128::from(b[1] - a[1]) * way[1];
            on / i128::from(long(from, to).max(1))
        };
        if deep(0).min(deep(1)) < i128::from(SIDE_LEAST) {
            return Err(Unlaid::Bend(between(from, to, 1, 2), width));
        }
        rings.push(vec![c[0][0], c[0][1], c[1][1], c[1][0]]);
    }
    // Where each plank is looked under: along its middle, and the platform, which lies as high as the last, all over.
    let middle = |i| [far(i), (far(i) + far(i + 1)) / 2, far(i + 1)].map(|q| along.point(q));
    let mut looks: Vec<Vec<Xz>> = (0..n).map(|i| middle(i).to_vec()).collect();
    let end = along.point(total);
    if deck.platform > 0 {
        let way = along.way(total);
        let on = stretched(way, deck.platform);
        let past = [end[0] + on[0], end[1] + on[1]];
        let ([a, b], [d, c]) = (
            sides(end, way, deck.platform / 2),
            sides(past, way, deck.platform / 2),
        );
        let ring = vec![a, b, c, d];
        if let Some(last) = looks.last_mut() {
            last.extend(ring.iter().copied().chain([between(end, past, 1, 2)]));
        }
        rings.push(ring);
    }
    let last = looks.len() - 1;
    let wet = |at: &Xz| under.water(*at).filter(|w| *w > under.ground(*at));
    let first = under.ground(along.point(0));
    let y0 = first + END_OVER;
    let mut ys: Vec<i64> = match deck.over_water {
        Some(over) => {
            let highest = looks.iter().flatten().filter_map(wet).max();
            let level = highest.map_or(y0, |w| y0.max(w + over));
            (0..n).map(|i| level.min(y0 + i * STEP_MOST)).collect()
        }
        None => hump([y0, under.ground(end) + END_OVER], deck.rise, n),
    };
    for (y, looks) in ys.iter_mut().zip(&looks) {
        for at in looks {
            *y = (*y).max(under.ground(*at) + OVER_GROUND);
            *y = wet(at).map_or(*y, |w| (*y).max(w + OVER_WATER));
        }
    }
    for i in 1..ys.len() {
        ys[i] = ys[i].max(ys[i - 1] - STEP_MOST);
    }
    for i in (1..ys.len()).rev() {
        ys[i - 1] = ys[i - 1].max(ys[i] - STEP_MOST);
    }
    let bank = |at: Xz, y: i64| match y - under.ground(at) {
        over if over > END_MOST => Err(Unlaid::End(at, over)),
        _ => Ok(()),
    };
    bank(along.point(0), ys[0])?;
    if deck.over_water.is_none() {
        bank(end, ys[last])?;
    }
    let top = ys[last];
    Ok((ys.into_iter().chain([top])).zip(rings).collect())
}

/// `n` heights, the first and the last `ends`, with a hump of `rise` in the middle, as much of it as leaves each at most
/// [`STEP_MOST`] from the next.
fn hump(ends: [i64; 2], rise: i64, n: i64) -> Vec<i64> {
    let ([y0, y1], steps) = (ends, n - 1);
    if steps < 1 {
        return vec![y0.max(y1)];
    }
    let slope = ((y1 - y0).abs() + steps - 1) / steps;
    // The hump's own first step, its largest, is 4 rise (steps - 1) / steps^2.
    let rise = match steps {
        1 => 0,
        _ => rise.min((STEP_MOST - slope).max(0) * steps * steps / (4 * (steps - 1))),
    };
    let height = |i: i64| {
        let over = 4 * i128::from(rise) * i128::from(i) * i128::from(steps - i);
        let line = i128::from(y1 - y0) * i128::from(i) * i128::from(steps);
        y0 + near(line + over, i128::from(steps) * i128::from(steps))
    };
    (0..n).map(height).collect()
}

/// How far from its line a deck may reach, mm: half the widest, or the largest platform past its end.
const REACH: i64 = 31_000;

/// The box round `points`, µm, `by` more on every side: least x, least z, most x, most z.
pub(crate) fn round(points: &[Xz], by: i64) -> [i64; 4] {
    let none = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    let bb = points.iter().fold(none, |b, p| {
        let ([x, z], [bx, bz, cx, cz]) = (*p, b);
        [bx.min(x), bz.min(z), cx.max(x), cz.max(z)]
    });
    [
        bb[0].saturating_sub(by),
        bb[1].saturating_sub(by),
        bb[2].saturating_add(by),
        bb[3].saturating_add(by),
    ]
}

/// The waters on the open ground of a tree, each with the box it lies in.
fn waters_of(tree: &Tree, ground: Handle) -> Result<Vec<([i64; 4], Water)>, String> {
    let mut waters = Vec::new();
    for &c in tree.children(ground).unwrap_or(&[]) {
        let water = |n: NodeRef<'_>| {
            plain(n.kind().as_str()) == PLACE && n.fields().contains_key(&F_PLACE_OF)
        };
        if !tree.node(c).is_some_and(water) {
            continue;
        }
        for w in Scene::of_child(tree, ground, c, None)?.waters {
            let points: Vec<Xz> = w.ring.iter().chain(&w.line).copied().collect();
            waters.push((round(&points, w.width.abs()), w));
        }
    }
    Ok(waters)
}

/// The ground and the waters as they lie under one deck.
struct Lie<'a> {
    terrain: Option<Terrain>,
    waters: Vec<&'a Water>,
}

impl Under for Lie<'_> {
    fn ground(&self, [x, z]: Xz) -> i64 {
        let y = (self.terrain.as_ref()).and_then(|t| t.height_at(x * 1000, z * 1000));
        near(y.unwrap_or(0).into(), 1000)
    }

    fn water(&self, [x, z]: Xz) -> Option<i64> {
        let there = |w: &&&Water| wet([**w], [x * 1000, z * 1000]);
        let level = self.waters.iter().filter(there).map(|w| w.level).max()?;
        Some(near(level.into(), 1000))
    }
}

pub(crate) fn int(v: i64) -> Value {
    match u64::try_from(v) {
        Ok(v) => Value::Uint(v),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    }
}

/// The deck of the thing at `h` as the surfaces of its floor ([`F_SURFACES`]), in the thing's frame: a floor stands at its
/// thing's origin (`Scene::of`), wherever the line goes.
fn laid_on(
    tree: &Tree,
    (ground, waters): (Handle, &[([i64; 4], Water)]),
    h: Handle,
    deck: &Deck,
) -> Result<Value, Unlaid> {
    let fields = tree.node(h).map(|n| n.fields());
    let line = fields.and_then(|f| f.get(&F_LINE)).map(ring_mm);
    let line = line
        .transpose()
        .map_err(Unlaid::Unread)?
        .unwrap_or_default();
    let width = match fields.and_then(|f| f.get(&F_LINE_WIDTH)) {
        Some(Value::Uint(w)) => i64::try_from(*w).ok(),
        _ => None,
    };
    let bb = round(&line, REACH * 1000);
    let on = tree.node(ground).map(|n| n.id());
    let terrain = on.map(|id| Terrain::within(tree, id, bb)).transpose();
    let lie = Lie {
        terrain: terrain.map_err(Unlaid::Unread)?.flatten(),
        waters: (waters.iter().filter(|w| meets(w.0, bb)))
            .map(|w| &w.1)
            .collect(),
    };
    let line: Vec<Xz> = line.iter().map(|p| p.map(|v| v / 1000)).collect();
    let laid = planks(deck, &line, width, &lie)?;
    let x = xform_to(tree, h, ground).map_err(Unlaid::Unread)?;
    let tilted = || Unlaid::Unread("it stands tilted, or outside the world".to_owned());
    let own = |[px, pz]: Xz, y: i64| {
        let p = x.back(Vec3::new(px * 1000, y * 1000, pz * 1000));
        p.map_err(|_| tilted())
    };
    let row = |(y, ring): Plank| {
        let ring = ring.into_iter().map(|p| {
            let p = own(p, y)?;
            Ok([p.x, p.y, p.z].map(|v| near(v.into(), 1000)))
        });
        let ring: Vec<[i64; 3]> = ring.collect::<Result<_, Unlaid>>()?;
        let level = ring.iter().map(|p| p[1]);
        let (least, most) = (level.clone().min(), level.max());
        let y = most.filter(|y| least.is_some_and(|l| y - l <= 1));
        let ring = ring
            .iter()
            .map(|p| Value::Array(vec![int(p[0]), int(p[2])]));
        let y = int(y.ok_or_else(tilted)?);
        Ok(Value::Array(vec![y, Value::Array(ring.collect())]))
    };
    let rows: Result<Vec<Value>, Unlaid> = laid.into_iter().map(row).collect();
    Ok(Value::Array(rows?))
}

/// Whether two floors' surfaces, or two things' boxes, are the same but for the rounding of a turned thing's: no number more than 2 mm apart.
pub(crate) fn alike(a: &Value, b: &Value) -> bool {
    let whole = |v: &Value| match v {
        Value::Uint(u) => Some(i128::from(*u)),
        Value::Nint(n) => Some(-1 - i128::from(*n)),
        _ => None,
    };
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b))
        }
        _ => match (whole(a), whole(b)) {
            (Some(a), Some(b)) => (a - b).abs() <= 2,
            _ => a == b,
        },
    }
}

/// A floor that is not where its thing's line has it: the thing, its floor (none yet, for one that is placed now) and
/// the surfaces it is to have, or why it cannot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Off {
    pub thing: Id,
    pub floor: Option<Id>,
    pub laid: Result<Value, Unlaid>,
}

/// A floor of the world's own, and its surfaces: none where it does not stand at its thing's origin, as one brought by
/// hand may not.
struct Own<'a> {
    id: Id,
    surfaces: Option<&'a Value>,
}

/// The floors at `h`: how many, and the world's own one.
fn floors(tree: &Tree, h: Handle) -> (usize, Option<Own<'_>>) {
    let (mut held, mut own) = (0, None);
    for &c in tree.children(h).unwrap_or(&[]) {
        let Some(n) = tree.node(c) else { continue };
        if plain(n.kind().as_str()) != FLOOR {
            continue;
        }
        held += 1;
        if own.is_none() && n.fields().contains_key(&F_LAID) {
            let there = |p: Place| p.position == Vec3::ZERO && p.orientation == Quat::IDENTITY;
            own = Some(Own {
                id: n.id(),
                surfaces: (n.fields().get(&F_SURFACES)).filter(|_| n.place().is_some_and(there)),
            });
        }
    }
    (held, own)
}

/// What the kind of a node says of its deck ([`Deck`]).
pub type DeckOf<'a> = &'a dyn Fn(&NodeRef<'_>) -> Option<Deck>;

/// What a change of the world from `before` to `after` leaves off its line, or off the ground under it: each floor the
/// world laid that is not where its thing's line has it by then, and each thing placed by the change that is to have one.
///
/// A floor that was off before, and that nothing here changes, is left: an edit answers for its own.
pub fn off(before: &Tree, after: &Tree, ground: Id, deck: DeckOf<'_>) -> Vec<Off> {
    let mut out = Vec::new();
    // The waters of each tree, read once a thing asks for them.
    let (mut now, mut then) = (None, None);
    let on =
        |tree: &Tree, waters: &mut Option<Result<Vec<_>, String>>, thing: Handle, deck: &Deck| {
            let gone = || Unlaid::Unread("the open ground is gone".to_owned());
            let ground = tree.handle(ground).ok_or_else(gone)?;
            match waters.get_or_insert_with(|| waters_of(tree, ground)) {
                Ok(waters) => laid_on(tree, (ground, waters), thing, deck),
                Err(why) => Err(Unlaid::Unread(why.clone())),
            }
        };
    let kids = after.handle(ground).and_then(|h| after.children(h));
    for &h in kids.unwrap_or(&[]) {
        let Some(n) = after.node(h) else { continue };
        let lined = n.fields().contains_key(&F_LINE);
        let Some(d) = lined.then(|| deck(&n)).flatten() else {
            continue;
        };
        let old = before.handle(n.id());
        let (held, own) = floors(after, h);
        if own.is_none() && (held > 0 || old.is_some()) {
            continue;
        }
        let laid = on(after, &mut now, h, &d);
        if let (Ok(laid), Some(own)) = (&laid, &own)
            && own.surfaces.is_some_and(|has| alike(has, laid))
        {
            continue;
        }
        // Not where it should be. If it was so before, and nothing here has to do with it, it is left.
        if let (Some(old), Some(own)) = (old, &own)
            && let Some(was) = floors(before, old).1
            && (was.id, was.surfaces) == (own.id, own.surfaces)
            && on(before, &mut then, old, &d) == laid
        {
            continue;
        }
        out.push(Off {
            thing: n.id(),
            floor: own.map(|o| o.id),
            laid,
        });
    }
    out
}

#[cfg(test)]
mod tests;
