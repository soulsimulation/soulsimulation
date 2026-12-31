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
use crate::ground::scene::{F_LINE, F_SOLIDS, Terrain, ring_mm};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::ways::Border;
use replica::tree::{Handle, NodeRef, Tree};
use std::collections::BTreeMap;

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
        let (under, side) = (
            [a[0].min(b[0]), a[1].max(b[1])],
            (a[1] - a[0]).max(b[1] - b[0]),
        );
        let more = open.take().and_then(|(o, across)| {
            let (y, across) = (
                [o.y[0].min(under[0]), o.y[1].max(under[1])],
                across.max(side),
            );
            let fits = y[1] - y[0] <= rise + across && long(o.ends[0], to) <= most;
            let longer = Bar {
                ends: [o.ends[0], to],
                y,
            };
            if !fits {
                out.push(o);
            }
            fits.then_some((longer, across))
        });
        open = more.or(Some((
            Bar {
                ends: [from, to],
                y: under,
            },
            side,
        )));
    }
    out.extend(open.map(|(o, _)| o));
    for b in &mut out {
        b.y = [b.y[0] - FOOT, b.y[1] + border.high];
    }
    out
}

/// The boxes of the thing at `h` ([`F_SOLIDS`]), in the ground's own frame, as its line is: what the ground's maps read
/// a shaped thing's boxes in, wherever the thing itself stands (`ground::scene`).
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
    let row = |bar: Bar| {
        let ([a, b], [low, high]) = (bar.ends, bar.y);
        let [dx, dz] = [0, 1].map(|k| b[k] - a[k]);
        // The turn that brings a box's own x along the line: its z then goes to the line's left.
        let yaw = replica::arrange::yaw_toward(-dz, dx, 0).unwrap_or(0) % 180_000;
        let [x, z] = [0, 1].map(|k| (a[k] + b[k]).div_euclid(2));
        let (half, thick) = ((long(a, b) + 1) / 2, (border.thick / 2).max(1));
        Value::Array([x, z, half, thick, yaw, low, high].map(int).to_vec())
    };
    let bars = bars(border, &line, &openings, &height)?;
    Ok(Value::Array(bars.into_iter().map(row).collect()))
}

/// The things on the open ground laid along a line that stand up along it by their kind, and have no boxes: each with
/// those it is to have.
pub fn bare(tree: &Tree, ground: Id, border: BorderOf<'_>) -> Vec<(Id, Value)> {
    let kids = tree.handle(ground).and_then(|h| tree.children(h));
    let one = |&h: &Handle| {
        let n = tree.node(h)?;
        let f = n.fields();
        if !f.contains_key(&F_LINE) || f.contains_key(&F_SOLIDS) {
            return None;
        }
        let boxes = laid_on(tree, ground, h, &border(&n)?).ok()?;
        Some((n.id(), boxes))
    };
    kids.unwrap_or(&[]).iter().filter_map(one).collect()
}

/// The line of node `id`, mm in the ground's frame; none for one without.
fn line_of(tree: &Tree, id: Id) -> Option<Vec<Xz>> {
    let n = tree.handle(id).and_then(|h| tree.node(h))?;
    let line = ring_mm(n.fields().get(&F_LINE)?).ok()?;
    Some(line.iter().map(|p| p.map(|v| v / 1000)).collect())
}

/// Half as thick as `boxes` ([`F_SOLIDS`]) of a thing are, mm: how far its side is from its line.
pub fn half_thick(boxes: &Value) -> i64 {
    let of = |b: &Value| match b {
        Value::Array(b) => match b.get(3) {
            Some(Value::Uint(half)) => i64::try_from(*half).ok(),
            _ => None,
        },
        _ => None,
    };
    match boxes {
        Value::Array(rows) => rows.iter().filter_map(of).max().unwrap_or(0),
        _ => 0,
    }
}

/// Places along the line of node `id`, one to each metre or so, each as the two points `off` to its left and right, mm
/// in the ground's frame.
pub fn beside(tree: &Tree, id: Id, off: i64) -> Vec<[Xz; 2]> {
    let mut out = Vec::new();
    for s in line_of(tree, id).unwrap_or_default().windows(2) {
        let (a, b) = (s[0], s[1]);
        if a == b {
            continue;
        }
        let (n, way) = ((long(a, b) / 1000).max(1), [b[0] - a[0], b[1] - a[1]]);
        out.extend((0..n).map(|i| sides(between(a, b, 2 * i + 1, 2 * n), way, off)));
    }
    out
}

/// How far the line of node `id` lies from `p`, a point of the ground's in mm; none for one without.
pub fn how_far(tree: &Tree, id: Id, p: Xz) -> Option<i64> {
    nearest(&line_of(tree, id)?, p).map(|(far, _)| far)
}

/// How far `line` lies from `p`, and how far along it from its first point the place nearest to `p` is, all mm.
fn nearest(line: &[Xz], p: Xz) -> Option<(i64, i64)> {
    let (mut before, mut out) = (0, None);
    for s in line.windows(2) {
        let (a, b) = (s[0], s[1]);
        let of = long(a, b);
        let along = |k: usize| i128::from(p[k] - a[k]) * i128::from(b[k] - a[k]);
        let t = near(along(0) + along(1), i128::from(of.max(1))).clamp(0, of);
        let here = (long(p, between(a, b, t, of)), before + t);
        out = out.filter(|o: &(i64, i64)| o.0 <= here.0).or(Some(here));
        before += of;
    }
    out
}

/// The openings of a thing laid along `line` ([`F_LINE`]) that has `said` ([`F_OPENINGS`]), with one more for a gate
/// `width` mm wide with its middle at `p`, mm. None where the line is further than `reach` from it, where an opening is
/// there already, and where the line cannot have one more.
pub fn opened_for(
    (line, said): (&Value, Option<&Value>),
    (p, width): (Xz, i64),
    reach: i64,
) -> Option<Value> {
    let line = ring_mm(line).ok()?;
    let line: Vec<Xz> = line.iter().map(|p| p.map(|v| v / 1000)).collect();
    let (far, along) = nearest(&line, p)?;
    let all = line.windows(2).map(|s| long(s[0], s[1])).sum();
    let mut rows = match said {
        Some(Value::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    };
    let there = openings(&Value::Array(rows.clone()), all).ok()?;
    if far > reach
        || rows.len() >= OPENINGS_MOST
        || !OPENING.contains(&width)
        || there.iter().any(|[a, b]| (a..=b).contains(&&along))
    {
        return None;
    }
    rows.push(Value::Array(vec![int(along), int(width)]));
    Some(Value::Array(rows))
}

/// [`F_LAID`] of one that a world's start left without boxes, since somebody was in it: the mark its creator is told by.
pub const OPEN: u64 = 2;

/// [`F_LAID`] of one that a world's start left without boxes, since a gate stands in it and it says no opening:
/// that is somebody's way in, and nobody could say an opening before [`F_OPENINGS`].
pub const GATED: u64 = 3;

/// [`F_LAID`] of one that a world's start left without boxes, since a house's door or a place to sit or lie would be shut
/// in by it: whoever lives there and is out could not come home.
pub const HOME: u64 = 4;

/// [`F_LAID`] of a thing laid along no line that a world's start left without the boxes its kind has by now: they would
/// shut off ground that has a way out, or a home (#12015). It gets them once a Soul has taken it away from there, or from
/// the next start that gives others their first boxes and finds the way free.
pub const SHUTS: u64 = 5;

/// Whether a start left the thing with `fields`, laid along no line, without its boxes ([`OPEN`], [`SHUTS`]).
pub fn held_back(fields: &BTreeMap<u64, Value>) -> bool {
    matches!(fields.get(&F_LAID), Some(Value::Uint(OPEN | SHUTS)))
        && ![F_LINE, F_SOLIDS].iter().any(|f| fields.contains_key(f))
}

/// Whether node `id` says an opening.
pub fn opened(tree: &Tree, id: Id) -> bool {
    let n = tree.handle(id).and_then(|h| tree.node(h));
    let says = |n: NodeRef<'_>| match n.fields().get(&F_OPENINGS) {
        Some(Value::Array(rows)) => !rows.is_empty(),
        _ => false,
    };
    n.is_some_and(says)
}

/// Whether the world laid the boxes of node `n` along its line.
pub fn laid(n: &NodeRef<'_>) -> bool {
    laid_in(n.fields())
}

/// [`laid`] of a node's fields.
pub fn laid_in(fields: &BTreeMap<u64, Value>) -> bool {
    fields.get(&F_LAID) == Some(&Value::Uint(1)) && fields.contains_key(&F_LINE)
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
