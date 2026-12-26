//! A thing laid along a line that stands up from the ground and stops who comes to it (#11141): a hedge, a fence, a
//! garden wall. Its kind says so (`geometry.border`, [`Border`]), and the world gives it walk boxes along its line, as
//! thick and as high as its kind says, whatever width the line was laid with. So a body goes round it as round anything
//! else with boxes (`crate::ground`), and a closed ring of it shuts what is in it.
//!
//! - **One box a stretch.** A box stands on each straight stretch of the line, end to end: two that meet in a bend share
//!   the point they bend at, so there is no gap to slip through.
//! - **An opening is a gap.** Where the thing says it has one ([`F_OPENINGS`]: a gate, a way through) no box stands.
//! - **It follows the ground.** A stretch is cut where the ground under it rises or falls by more than [`RISE`]. Each box
//!   goes from below the lowest ground under it to the thing's height over the highest, so nobody steps over it or under
//!   it on a slope.
//! - **It follows the line** ([`off`]), as a deck does (`crate::decks`): a change of the line, of the thing's own place or
//!   of the ground under it makes the boxes anew.
//! - **The world's own boxes alone.** A thing that has them is marked ([`F_LAID`]). One with boxes and no mark, a
//!   template's or a creator's own, is left as it is. One that was laid before its kind had the word gets them at the
//!   world's next start ([`bare`]).
//! - **What is stepped over stops nobody.** One no higher than a step ([`stops`]), an edging, gets no box.
//! - **It meets others.** A fence ends at a house's wall and a hedge crosses another's end: boxes the world laid along a
//!   line are in nobody's way as solids through solids ([`laid`], `crate::edit::safety`), only in a body's.

use crate::decks::{F_LAID, Unlaid, Xz, alike, between, int, long, near, round, sides};
use crate::ground::STEP;
use crate::ground::scene::{F_LINE, F_SOLIDS, Terrain, ring_mm, xform_to};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::ways::Border;
use replica::pose::Vec3;
use replica::tree::{Handle, NodeRef, Tree};

/// The openings of a thing laid along a line: rows `[middle, width]`, whole mm, the middle as far along the line from its
/// first point.
pub const F_OPENINGS: u64 = 172;
/// How wide an opening may be, mm: from what a body walks through. And how many a line may have.
const OPENING: std::ops::RangeInclusive<i64> = 800..=20_000;
const OPENINGS_MOST: usize = 64;

/// How far apart the ground under a line is looked at, mm.
const LOOK: i64 = 500;
/// How much the ground may rise and fall under one box, mm, and how long a box may be.
const RISE: i64 = 300;
const LONG: i64 = 16_000;
/// How far a box goes down into the ground, mm.
const FOOT: i64 = 300;
/// The most boxes a thing is laid with. A line over uneven ground that would need more has them longer, over more of a
/// rise each.
pub const BOXES_MOST: usize = 500;

/// The longest line, mm.
pub const LONGEST: i64 = LONG * BOXES_MOST as i64;

/// Whether one of `border` stops who comes to it: it is higher than what a body steps over.
pub fn stops(border: &Border) -> bool {
    border.high > STEP
}

/// One box along the line: the ends of its middle line, mm in the ground's frame, and its lowest and highest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub ends: [Xz; 2],
    pub y: [i64; 2],
}

/// The openings in `v` ([`F_OPENINGS`]) of a thing whose line is `far` mm long: each from where to where along it, the
/// first first.
fn openings(v: &Value, far: i64) -> Result<Vec<[i64; 2]>, Unlaid> {
    let number = |v: &Value| match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        _ => None,
    };
    let one = |row: &Value| {
        let Value::Array(row) = row else { return None };
        let [middle, width] = row.as_slice() else {
            return None;
        };
        let (middle, width) = (number(middle)?, number(width)?);
        (OPENING.contains(&width) && middle <= far)
            .then(|| [middle - width / 2, middle + width / 2])
    };
    let rows = match v {
        Value::Array(rows) if rows.len() <= OPENINGS_MOST => rows.iter().map(one).collect(),
        _ => None,
    };
    let mut rows: Vec<[i64; 2]> = rows.ok_or(Unlaid::Opening(far))?;
    rows.sort_unstable();
    Ok(rows)
}

/// The parts of a stretch from `at` to `at + far` along its line that no opening takes, from its own beginning.
fn between_openings(openings: &[[i64; 2]], at: i64, far: i64) -> Vec<[i64; 2]> {
    let (mut out, mut from) = (Vec::new(), 0);
    for [a, b] in openings.iter().map(|o| o.map(|v| (v - at).clamp(0, far))) {
        if a > from {
            out.push([from, a]);
        }
        from = from.max(b);
    }
    if from < far {
        out.push([from, far]);
    }
    out
}

/// The boxes of a thing laid along `line`, mm, with `border` and with `openings` in it ([`openings`]), over the ground
/// whose height at a point `ground` says (the module's notes).
pub fn bars(
    border: &Border,
    line: &[Xz],
    openings: &[[i64; 2]],
    ground: &dyn Fn(Xz) -> i64,
) -> Result<Vec<Bar>, Unlaid> {
    // Each stretch as the points it is looked at, each with the lowest and the highest ground there across the thing.
    let mut stretches: Vec<Vec<(Xz, [i64; 2])>> = Vec::new();
    let mut total = 0;
    let mut parts = Vec::new();
    for s in line.windows(2).filter(|s| s[0] != s[1]) {
        let far = long(s[0], s[1]);
        let part = |t: [i64; 2]| t.map(|t| between(s[0], s[1], t, far));
        parts.extend(between_openings(openings, total, far).into_iter().map(part));
        total += far;
        if total > LONGEST || parts.len() > BOXES_MOST {
            return Err(Unlaid::Border(total, parts.len()));
        }
    }
    if total == 0 {
        return Err(Unlaid::Border(0, 0));
    }
    for s in parts.iter().filter(|s| s[0] != s[1]) {
        let n = (long(s[0], s[1]) + LOOK - 1) / LOOK;
        let at = |i| {
            let p = between(s[0], s[1], i, n);
            let ys = sides(p, [s[1][0] - s[0][0], s[1][1] - s[0][1]], border.thick / 2);
            let ys = [p, ys[0], ys[1]].map(ground);
            (
                p,
                [ys[0].min(ys[1]).min(ys[2]), ys[0].max(ys[1]).max(ys[2])],
            )
        };
        stretches.push((0..=n).map(at).collect());
    }
    let mut most = [RISE, LONG];
    loop {
        let bars: Vec<Bar> = stretches
            .iter()
            .flat_map(|s| cut(border, s, most))
            .collect();
        if bars.len() <= BOXES_MOST {
            return Ok(bars);
        }
        most = most.map(|v| 2 * v);
    }
}

/// One stretch as boxes, each at most `most` long, the ground along it rising or falling by at most `rise`; what it does
/// across the thing comes on top, as it is under every part of it.
fn cut(border: &Border, looks: &[(Xz, [i64; 2])], [rise, most]: [i64; 2]) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::new();
    let mut open: Option<(Bar, i64)> = None;
    for s in looks.windows(2) {
        let ((from, a), (to, b)) = (s[0], s[1]);
        let (under, side) = ([a[0].min(b[0]), a[1].max(b[1])], (a[1] - a[0]).max(b[1] - b[0]));
        let more = open.take().and_then(|(o, across)| {
            let (y, across) = ([o.y[0].min(under[0]), o.y[1].max(under[1])], across.max(side));
            let fits = y[1] - y[0] <= rise + across && long(o.ends[0], to) <= most;
            let longer = Bar { ends: [o.ends[0], to], y };
            if !fits {
                out.push(o);
            }
            fits.then_some((longer, across))
        });
        open = more.or(Some((Bar { ends: [from, to], y: under }, side)));
    }
    out.extend(open.map(|(o, _)| o));
    for b in &mut out {
        b.y = [b.y[0] - FOOT, b.y[1] + border.high];
    }
    out
}

/// The boxes of the thing at `h` ([`F_SOLIDS`]), in its own frame: its line is the ground's.
fn laid_on(tree: &Tree, ground: Id, h: Handle, border: &Border) -> Result<Value, Unlaid> {
    let line = tree
        .node(h)
        .and_then(|n| n.fields().get(&F_LINE).map(ring_mm));
    let line = line
        .transpose()
        .map_err(Unlaid::Unread)?
        .unwrap_or_default();
    let bb = round(&line, border.thick * 1000);
    let terrain = Terrain::within(tree, ground, bb).map_err(Unlaid::Unread)?;
    let height = |[x, z]: Xz| {
        let y = terrain
            .as_ref()
            .and_then(|t| t.height_at(x * 1000, z * 1000));
        near(y.unwrap_or(0).into(), 1000)
    };
    let line: Vec<Xz> = line.iter().map(|p| p.map(|v| v / 1000)).collect();
    let far = line.windows(2).map(|s| long(s[0], s[1])).sum();
    let gaps = tree
        .node(h)
        .and_then(|n| n.fields().get(&F_OPENINGS).map(|v| openings(v, far)));
    let openings = gaps.transpose()?.unwrap_or_default();
    let gone = || Unlaid::Unread("the open ground is gone".to_owned());
    let x = xform_to(tree, h, tree.handle(ground).ok_or_else(gone)?).map_err(Unlaid::Unread)?;
    let tilted = || Unlaid::Unread("it stands tilted, or outside the world".to_owned());
    let own = |[px, pz]: Xz, y: i64| {
        let p = x.back(Vec3::new(px * 1000, y * 1000, pz * 1000));
        let p = p.map_err(|_| tilted())?;
        Ok([p.x, p.y, p.z].map(|v| near(v.into(), 1000)))
    };
    let row = |bar: Bar| {
        let ([a, b], [low, high]) = (bar.ends, bar.y);
        let (from, to) = (own(a, low)?, own(b, low)?);
        let top = own(a, high)?;
        // Upright, and level: its foot as low at both ends, its top over its foot.
        if (from[1] - to[1]).abs() > 1 || (top[0] - from[0]).abs() + (top[2] - from[2]).abs() > 2 {
            return Err(tilted());
        }
        let way = [to[0] - from[0], to[2] - from[2]];
        // The turn that brings a box's own x along the line: its z then goes to the line's left.
        let yaw = replica::arrange::yaw_toward(-way[1], way[0], 0).unwrap_or(0) % 180_000;
        let half = (long([0, 0], way) + 1) / 2;
        let middle = [0, 2].map(|k| (from[k] + to[k]).div_euclid(2));
        let thick = (border.thick / 2).max(1);
        let numbers = [middle[0], middle[1], half, thick, yaw, from[1], top[1]];
        Ok(Value::Array(numbers.map(int).to_vec()))
    };
    let rows: Result<Vec<Value>, Unlaid> = (bars(border, &line, &openings, &height)?.into_iter())
        .map(row)
        .collect();
    Ok(Value::Array(rows?))
}

/// The things on the open ground laid along a line that stand up along it by their kind, and have no boxes: each with
/// those it is to have.
pub fn bare(tree: &Tree, ground: Id, border: BorderOf<'_>) -> Vec<(Id, Value)> {
    let kids = tree.handle(ground).and_then(|h| tree.children(h));
    let one = |&h: &Handle| {
        let n = tree.node(h)?;
        let f = n.fields();
        if !f.contains_key(&F_LINE) || f.contains_key(&F_SOLIDS) || f.contains_key(&F_LAID) {
            return None;
        }
        let boxes = laid_on(tree, ground, h, &border(&n)?).ok()?;
        Some((n.id(), boxes))
    };
    kids.unwrap_or(&[]).iter().filter_map(one).collect()
}

/// How far the line of node `id` lies from `p`, a point of the ground's in mm; none for one without.
pub fn how_far(tree: &Tree, id: Id, p: Xz) -> Option<i64> {
    let n = tree.handle(id).and_then(|h| tree.node(h))?;
    let line = ring_mm(n.fields().get(&F_LINE)?).ok()?;
    let line: Vec<Xz> = line.iter().map(|p| p.map(|v| v / 1000)).collect();
    let from = |s: &[Xz]| {
        let (a, b) = (s[0], s[1]);
        let of = long(a, b);
        let along = |k: usize| i128::from(p[k] - a[k]) * i128::from(b[k] - a[k]);
        let t = near(along(0) + along(1), i128::from(of.max(1)));
        long(p, between(a, b, t.clamp(0, of), of))
    };
    line.windows(2).map(from).min()
}

/// Whether the world laid the boxes of node `n` along its line.
pub fn laid(n: &NodeRef<'_>) -> bool {
    [F_LAID, F_LINE].iter().all(|f| n.fields().contains_key(f))
}

/// A thing whose boxes are not where its line has them, and the boxes it is to have, or why it cannot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Off {
    pub thing: Id,
    pub laid: Result<Value, Unlaid>,
}

/// What the kind of a node says of how it stands along its line ([`Border`]).
pub type BorderOf<'a> = &'a dyn Fn(&NodeRef<'_>) -> Option<Border>;

/// What a change of the world from `before` to `after` leaves off its line, or off the ground under it: each thing with
/// the world's own boxes that are not where its line has them by then, and each placed by the change that is to have some.
///
/// One that was off before, and that nothing here changes, is left: an edit answers for its own.
pub fn off(before: &Tree, after: &Tree, ground: Id, border: BorderOf<'_>) -> Vec<Off> {
    let mut out = Vec::new();
    let kids = after.handle(ground).and_then(|h| after.children(h));
    for &h in kids.unwrap_or(&[]) {
        let Some(n) = after.node(h) else { continue };
        let lined = n.fields().contains_key(&F_LINE);
        let Some(b) = lined.then(|| border(&n)).flatten() else {
            continue;
        };
        let old = before.handle(n.id());
        let was = old.and_then(|h| before.node(h));
        let (own, has) = (laid(&n), n.fields().get(&F_SOLIDS));
        if !own && (has.is_some() || old.is_some()) {
            continue;
        }
        let laid_now = laid_on(after, ground, h, &b);
        if let (Ok(now), Some(has)) = (&laid_now, has)
            && alike(has, now)
        {
            continue;
        }
        // Not where it should be. If it was so before, and nothing here has to do with it, it is left.
        if let Some(old) = old
            && was.is_some_and(|w| laid(&w) && w.fields().get(&F_SOLIDS) == has)
            && laid_on(before, ground, old, &b) == laid_now
        {
            continue;
        }
        out.push(Off {
            thing: n.id(),
            laid: laid_now,
        });
    }
    out
}

#[cfg(test)]
mod tests;
