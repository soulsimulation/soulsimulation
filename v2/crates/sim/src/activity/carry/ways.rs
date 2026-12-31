//! The ways a load goes, over one step, in a turn or on its way up, and what it meets there.

use super::*;

/// The point `along` µm from the start of the polyline `path` (its end beyond it).
pub(super) fn at(path: &[Xz], along: i64) -> Xz {
    let mut left = along;
    for w in path.windows(2) {
        let l = len([w[1][0] - w[0][0], w[1][1] - w[0][1]]);
        if left <= l {
            let d = scale([w[1][0] - w[0][0], w[1][1] - w[0][1]], left, l);
            return [w[0][0] + d[0], w[0][1] + d[1]];
        }
        left -= l;
    }
    *path.last().unwrap_or(&[0, 0])
}

/// Where the follower is on the trail when the leader is `along` µm from its start: the point behind it, on the
/// path, [`SPAN`] away (to within a millimetre).
pub(super) fn trail(path: &[Xz], along: i64, span: i64) -> Xz {
    let lead = at(path, along);
    let (mut lo, mut hi) = (0, along);
    while hi - lo > 1_000 {
        let mid = (lo + hi) / 2;
        let p = at(path, mid);
        if len([lead[0] - p[0], lead[1] - p[1]]) > span {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(path, lo)
}

/// Sweeps the board along `path` (the open ground's plan, µm), the follower starting at its first point and the leader
/// [`SPAN`] along it, the leader walking on to its end and the follower keeping to its trail. Refused before the lift
/// as `carry-board-clips` at the first pose whose board overlaps fixed geometry: how far along, and where.
pub fn sweep(path: &[Xz], fixed: &Fixed) -> R<u64> {
    sweep_load(path, fixed, &Load::board(), SPAN)
}

/// What a refusal says of a load that meets a fixed box (#8885): the load's outline and the heights it spans as it
/// is carried, the box and its heights, each as they were compared and nothing else. A box of every height (one with
/// no heights given) is said so.
fn met_words(what: &str, q: &Quad, held: [i64; 2], f: &Quad, span: [i64; 2]) -> String {
    format!(
        "the {what} between ({}, {}) and ({}, {}) mm, from {} to {} mm above the floor, meets the box at ({}, {}) mm, {}",
        q[0][0] / 1000,
        q[0][1] / 1000,
        q[2][0] / 1000,
        q[2][1] / 1000,
        held[0] / 1000,
        held[1] / 1000,
        f[0][0] / 1000,
        f[0][1] / 1000,
        span_words(span)
    )
}

/// A box's heights in words, mm above the floor; one with no heights given spans all of them.
pub(super) fn span_words([lo, hi]: [i64; 2]) -> String {
    if lo == i64::MIN || hi == i64::MAX {
        "of every height".to_owned()
    } else {
        format!("from {} to {} mm above the floor", lo / 1000, hi / 1000)
    }
}

/// Where a sweep's load first met a fixed box: how far along the route, its outline there and the heights it spans
/// as it is carried, the box and its heights.
pub(super) struct Met {
    pub(super) along: i64,
    pub(super) load: Quad,
    pub(super) held: [i64; 2],
    pub(super) fixed: Quad,
    pub(super) span: [i64; 2],
}

/// [`sweep`] for `load`, its carriers `span` µm apart (0.135 C2), as it is carried ([`Load::as_held`]).
pub fn sweep_load(path: &[Xz], fixed: &Fixed, load: &Load, span: i64) -> R<u64> {
    sweep_met(path, fixed, load, span)?.map_err(|m| Refusal {
        name: "carry-board-clips",
        detail: format!(
            "{} mm along the route, {}",
            m.along / 1000,
            met_words("load", &m.load, m.held, &m.fixed, m.span)
        ),
    })
}

/// [`sweep_load`], its first meeting as what was compared ([`Met`]) for the caller to say.
pub(super) fn sweep_met(path: &[Xz], fixed: &Fixed, load: &Load, span: i64) -> R<Result<u64, Met>> {
    // #8885: the shape as it is carried, its own rectangle on the plan and the heights from its foot to its top,
    // joined with a walking body's: every box a body meets stops it as before, and so does a lintel over a body's
    // head that the load reaches, or a low box its foot does.
    let (plan, held) = load.as_held()?;
    let band = [held[0].min(BODY_LOW * 1000), held[1].max(BODY_HIGH * 1000)];
    let total: i64 = path
        .windows(2)
        .map(|w| len([w[1][0] - w[0][0], w[1][1] - w[0][1]]))
        .sum();
    if total < span {
        return refuse("carry-route-too-short", format!("{total} µm"));
    }
    let mut poses = 0;
    let mut along = span;
    loop {
        let lead = at(path, along);
        let q = outline(lead, trail(path, along, span), &plan);
        if let Some((f, span_of)) = fixed.hit_span(&q, band, &[]) {
            return Ok(Err(Met {
                along: along - span,
                load: q,
                held,
                fixed: *f,
                span: span_of,
            }));
        }
        poses += 1;
        if along >= total {
            return Ok(Ok(poses));
        }
        along = (along + SWEEP_STEP).min(total);
    }
}

/// Whether `load` may be carried from carriers at `from` to carriers at `to` (each `(front, back)` on the open ground's
/// plan, µm) without meeting fixed geometry (0.135 C7): its outline between them at every [`SWEEP_STEP`] of either
/// end on the way, both ends moving together, clear of `fixed` but the outlines in `but` and those wholly above or
/// below it, as it is held ([`Load::as_held`]); else `carry-load-blocked`, naming where.
pub fn way(fixed: &Fixed, load: &Load, from: (Xz, Xz), to: (Xz, Xz), but: &[Quad]) -> R<()> {
    let (load, band) = load.as_held()?;
    let moved = |a: Xz, b: Xz| len([b[0] - a[0], b[1] - a[1]]);
    let far = moved(from.0, to.0).max(moved(from.1, to.1));
    let n = far.div_euclid(SWEEP_STEP) + 1;
    let between = |a: Xz, b: Xz, k: i64| {
        let d = scale([b[0] - a[0], b[1] - a[1]], k, n);
        [a[0] + d[0], a[1] + d[1]]
    };
    for k in 1..=n {
        let q = outline(between(from.0, to.0, k), between(from.1, to.1, k), &load);
        if let Some((f, span)) = fixed.hit_span(&q, band, but) {
            return refuse("carry-load-blocked", met_words("load", &q, band, f, span));
        }
    }
    Ok(())
}

/// The outline on the plan of `load`'s own material with its carry's node at `(p, q)` (its position and turn on its
/// ground, µm), when it lies level there and is turned only about the vertical (the node's turn, and that turn with
/// the load's own on it, are both yaws): the rectangle of its length and width as the two turns leave it on its
/// ground, about its middle over the node. A yaw-held load keeps its original rectangle: bounding it in the crew
/// frame first and then turning that box would enlarge the occupied material when the two representations
/// counter-rotate (a load held from opposite sides, off its ends, lies across its carriers' line). None for a node or
/// a load turned off level, whose outline each reader bounds.
pub(super) fn level_outline(load: &Load, (p, q): (Vec3, Quat)) -> R<Option<Quad>> {
    let material = q.then(load.turn).map_err(pose_refusal)?;
    let [_, qx, _, qz] = q.parts();
    let [_, mx, _, mz] = material.parts();
    if qx != 0 || qz != 0 || mx != 0 || mz != 0 {
        return Ok(None);
    }
    let corner = |x: i64, z: i64| -> R<Xz> {
        let v = material
            .rotate(Vec3::new(x * load.half.x, 0, z * load.half.z))
            .map_err(pose_refusal)?;
        let v = p.plus(v).map_err(pose_refusal)?;
        Ok([v.x, v.z])
    };
    Ok(Some([
        corner(1, 1)?,
        corner(1, -1)?,
        corner(-1, -1)?,
        corner(-1, 1)?,
    ]))
}

/// The outline on the plan of `load` at rest under its carry's node at `(p, q)` (its position and turn on its
/// ground, µm: a set-down rests its middle under the node, turned as it is held, [`Load::resting`]): the material
/// that a box under it can bear up ([`rest_top`], #8569). A load lying level, turned only about the vertical, has
/// its own rectangle on its ground, the one [`outline_at`] takes it to occupy, whichever way its carriers' line runs
/// under it; one turned off level keeps the bounds of its turned corners along the node's turn ([`Load::as_held`]).
pub fn resting_outline(load: &Load, (p, q): (Vec3, Quat)) -> R<Quad> {
    if let Some(own) = level_outline(load, (p, q))? {
        return Ok(own);
    }
    let (plan, _) = load.as_held()?;
    let d = q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose_refusal)?;
    let h = scale([d.x, d.z], 1_000_000, len([d.x, d.z]));
    let (front, back) = ([p.x + h[0], p.z + h[1]], [p.x - h[0], p.z - h[1]]);
    Ok(outline(front, back, &plan))
}

/// `load`'s outline on the plan with its carry's node at `node` (its position and turn on its ground, µm), and the
/// heights it spans above `floor` (its carriers' feet, µm in the ground's frame): what it takes up as it is held
/// about its middle, on a set-in's track as on a carry. Yaw-held material uses its composed orientation directly;
/// tilted material retains the conservative held-frame bounds ([`Load::held_half`]).
pub fn outline_at(load: &Load, (p, q): (Vec3, Quat), floor: i64) -> R<(Quad, [i64; 2])> {
    if let Some(own) = level_outline(load, (p, q))? {
        let middle = p.y + load.above - floor;
        return Ok((own, [middle - load.half.y, middle + load.half.y]));
    }
    let e = load.held_half()?;
    let u = q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose_refusal)?;
    if u.x == 0 && u.z == 0 {
        return refuse(
            "part-pose",
            "a load held on end has no outline along the ground",
        );
    }
    let plan = Load {
        half_length: e.x,
        half_width: e.z,
        ..*load
    };
    let middle = p.y + load.above - floor;
    Ok((
        outline([p.x + u.x, p.z + u.z], [p.x - u.x, p.z - u.z], &plan),
        [middle - e.y, middle + e.y],
    ))
}

/// Whether `load` may rise from where it lies, its carry's node at `from`, straight up to `to` (its place on the
/// plan and its turn kept, [`Carry::straight_up`]; both on its ground, µm) past `fixed`, read as its carriers at
/// `floor` meet it (their feet's height, [`Fixed::seen_from`]): its own outline, every height it passes from its
/// lowest side at rest to its top as it is held, against every box, low ones too. A box is judged by its heights,
/// never by its outline: whatever reaches into the heights above the load's top at rest stops it, and one that only
/// stands within its heights at rest (one it lies against) it may leave, as a carry's first step may
/// ([`Carry::began_in`]); one it only touches (what it rests on) it does not meet. `fixed` is read without the load
/// itself, whose own box is not in its way. Else `carry-load-blocked`, naming the box (#8446: the whole rise is
/// judged before the load changes hands).
pub fn rise_way(
    fixed: &Fixed,
    load: &Load,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    floor: i64,
) -> R<()> {
    let (q, rest) = outline_at(load, from, floor)?;
    let (_, top) = outline_at(load, to, floor)?;
    let band = [rest[0].min(top[0]), rest[1].max(top[1])];
    let stops = |k: &usize| {
        let [lo, hi] = fixed.heights[*k];
        let over = rest[1] < band[1] && lo < band[1] && hi > rest[1];
        let under = hi <= rest[0] && hi > band[0];
        (over || under) && overlap(&q, &fixed.quads[*k])
    };
    match fixed.near(bounds(&q)).into_iter().find(stops) {
        Some(k) => refuse(
            "carry-load-blocked",
            format!(
                "lifted straight up from {} mm to {} mm above its carriers' floor, the load meets the box at ({}, {}) \
                 mm; next: clear what is over it",
                band[0] / 1000,
                band[1] / 1000,
                fixed.quads[k][0][0] / 1000,
                fixed.quads[k][0][1] / 1000
            ),
        ),
        None => Ok(()),
    }
}

/// Whether `load` may be lifted from where it lies, its carry's node at `from`, into its carriers' hands, its node
/// at `to` (#8885: any lift, a tall load's above all), past `fixed` read as its carriers at `floor` meet it: its
/// outline as it is carried against every box that reaches into the heights between its top at rest and its top as
/// carried. A box it already meets where it lies (one it stands against, its own) is not counted: the rise brings it
/// into nothing new there, and its first step may leave it ([`Carry::began_in`]). One outline, once per lift. Else
/// `carry-load-blocked` with the heights compared, the load's as carried and the box's, and the next
/// ([`lift_advice`]): where its two carriers stand to lift it from where it lies, else to clear what is in its way.
/// The words fit [`LIFT_WORDS_MOST`]: when they would not, the box's clause goes first.
pub fn lift_way(
    fixed: &Fixed,
    load: &Load,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    floor: i64,
) -> R<()> {
    let Some((k, top)) = lift_meets(fixed, load, from, to, floor, 0)? else {
        return Ok(());
    };
    refuse(
        "carry-load-blocked",
        lift_words(fixed, k, top, lift_advice(fixed, load, from, floor)),
    )
}

/// [`lift_way`]'s words for the box `k` of `fixed` met, the load's heights as carried `top` (µm above the floor), and
/// the places [`lift_advice`] found. Advice that could not be worked out (`Err`) is the plain next: it never replaces
/// the refusal (#8961). Within [`LIFT_WORDS_MOST`]: when the whole would not be, the box's clause goes first.
pub(super) fn lift_words(
    fixed: &Fixed,
    k: usize,
    top: [i64; 2],
    advice: R<Option<[Xz; 2]>>,
) -> String {
    let next = match advice {
        Ok(Some([back, front])) => format!(
            "lift it where it lies, front at ({}, {}) mm, back at ({}, {}) mm",
            front[0] / 1000,
            front[1] / 1000,
            back[0] / 1000,
            back[1] / 1000
        ),
        _ => "clear what is in its way".to_owned(),
    };
    let reach = format!(
        "lifted, it reaches from {} to {} mm above the floor",
        top[0] / 1000,
        top[1] / 1000
    );
    let words = format!(
        "{reach}; the box at ({}, {}) mm is {}; next: {next}",
        fixed.quads[k][0][0] / 1000,
        fixed.quads[k][0][1] / 1000,
        span_words(fixed.heights[k])
    );
    if words.len() > LIFT_WORDS_MOST {
        format!("{reach}; next: {next}")
    } else {
        words
    }
}

/// The most bytes of [`lift_way`]'s words, so the whole refusal fits an answer's detail
/// (`replica::intents::DETAIL_MOST`, 240): what is left of it after the thing's short id and `: ` that worldd puts
/// first (`ff:` and a counter of up to 20 digits, 25 bytes).
pub const LIFT_WORDS_MOST: usize = 240 - 25;

/// How much a lift [`lift_way`] advises is grown on the plan each way when it is judged, µm: a holder this near its
/// place stands on it ([`crate::spots::ARRIVED`]), so carriers who arrive that far off the places it names bring the
/// load at most that far off too, and a lift clear by a hair is not advised and then refused again in the same words.
pub const LIFT_ADVICE_MARGIN: i64 = crate::spots::ARRIVED;

/// Where the back and the front carrier of `load` stand on the plan (µm) to lift it from where it lies, its carry's
/// node at `from`, when that is worth saying (#8961: carriers off its line bring it between them, onto what is beside
/// it): at [`Load::places`] along it, each where a standing body keeps its ground clear of `fixed` (the octagon
/// within [`END_CLEAR`]'s disc, in a walking body's heights: no post or wall where it would stand), and the load lifted from there, grown by
/// [`LIFT_ADVICE_MARGIN`], meeting nothing. None otherwise. Only the boxes are read, not the ground under the places.
fn lift_advice(fixed: &Fixed, load: &Load, from: (Vec3, Quat), floor: i64) -> R<Option<[Xz; 2]>> {
    let Some([back, front]) = lift_stations(load, from)? else {
        return Ok(None);
    };
    // The ground a standing body keeps from a box ([`END_CLEAR`]: a standard body's radius and the walk's margin), as
    // the regular octagon within that disc, its corners on it at 22.5° and every 45° after: as three quads, a middle
    // band and a cap either side of it. Nearer than its sides (0.92 of the disc) there is no box, so none within a
    // body's own radius either.
    let (c, n) = (END_CLEAR * 924 / 1000, END_CLEAR * 383 / 1000);
    let body = |p: Xz| -> [Quad; 3] {
        let v = [
            [c, n],
            [n, c],
            [-n, c],
            [-c, n],
            [-c, -n],
            [-n, -c],
            [n, -c],
            [c, -n],
        ]
        .map(|d| [p[0] + d[0], p[1] + d[1]]);
        [
            [v[0], v[1], v[2], v[3]],
            [v[0], v[3], v[4], v[7]],
            [v[4], v[5], v[6], v[7]],
        ]
    };
    if [back, front]
        .into_iter()
        .flat_map(body)
        .any(|q| fixed.hit(&q).is_some())
    {
        return Ok(None);
    }
    let there = Carry::pose_at(
        Vec3::new(front[0], floor, front[1]),
        Vec3::new(back[0], floor, back[1]),
        load.carried,
    )?;
    Ok(
        lift_meets(fixed, load, from, there, floor, LIFT_ADVICE_MARGIN)?
            .is_none()
            .then_some([back, front]),
    )
}

/// [`lift_way`]'s judgement: the first box of `fixed` the load lifted from `from` to `to` newly meets, its outline
/// there grown by `grow` each way on the plan (µm), and its heights as carried there (µm above `floor`), or None.
fn lift_meets(
    fixed: &Fixed,
    load: &Load,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    floor: i64,
    grow: i64,
) -> R<Option<(usize, [i64; 2])>> {
    let (q, top) = outline_at(load, to, floor)?;
    let q = grown(&q, grow);
    // A load lying at a pose with no outline along the ground is in nothing by that measure.
    let lies = outline_at(load, from, floor).ok();
    let rest_top = lies.map_or(top[0], |(_, rest)| rest[1]);
    if top[1] <= rest_top {
        return Ok(None);
    }
    let stops = |k: &usize| {
        let [lo, hi] = fixed.heights[*k];
        let f = &fixed.quads[*k];
        let began = lies.is_some_and(|(at, rest)| lo < rest[1] && hi > rest[0] && overlap(&at, f));
        lo < top[1] && hi > rest_top && !began && overlap(&q, f)
    };
    Ok(fixed
        .near(bounds(&q))
        .into_iter()
        .find(stops)
        .map(|k| (k, top)))
}

/// The rectangle `q` (its corners in order round it) grown by `by` µm each way along its own two sides.
pub(super) fn grown(q: &Quad, by: i64) -> Quad {
    if by == 0 {
        return *q;
    }
    let side = |a: Xz, b: Xz| {
        let d = [b[0] - a[0], b[1] - a[1]];
        scale(d, by, len(d).max(1))
    };
    let (u, v) = (side(q[0], q[1]), side(q[0], q[3]));
    let c = [
        (q[0][0] + q[1][0] + q[2][0] + q[3][0]) / 4,
        (q[0][1] + q[1][1] + q[2][1] + q[3][1]) / 4,
    ];
    let dot =
        |a: Xz, b: Xz| i128::from(a[0]) * i128::from(b[0]) + i128::from(a[1]) * i128::from(b[1]);
    q.map(|p| {
        let d = [p[0] - c[0], p[1] - c[1]];
        let (su, sv) = (dot(d, u).signum() as i64, dot(d, v).signum() as i64);
        [p[0] + su * u[0] + sv * v[0], p[1] + su * u[1] + sv * v[1]]
    })
}

/// Where the back and the front carrier of `load` stand on the plan (µm) to lift it from where it lies, its carry's
/// node at `from`: along the node's +x (from the back toward the front), at [`Load::places`] from its middle. None
/// when that axis is upright, with no line on the plan.
pub(super) fn lift_stations(load: &Load, from: (Vec3, Quat)) -> R<Option<[Xz; 2]>> {
    let x = from
        .1
        .rotate(Vec3::new(1_000_000, 0, 0))
        .map_err(pose_refusal)?;
    let a = [x.x, x.z];
    if 2 * len(a) < 1_000_000 {
        return Ok(None);
    }
    let middle = [from.0.x, from.0.z];
    let [b, f] = load.places();
    Ok(Some([
        Load::stand_at(middle, a, [b, 0]),
        Load::stand_at(middle, a, [f, 0]),
    ]))
}

/// Whether `load` may go from its node at `from` to its node at `to` (position in a straight line, turn blended, as
/// [`between`] has it) without meeting fixed geometry: its outline at every [`SWEEP_STEP`] of the way, at the height
/// it has there, against every box of `fixed` it does not pass over or under; touching is not meeting (a part slides
/// on the top of the one it will rest on). Else `part.way-blocked`, naming where and what.
pub fn node_way(
    fixed: &Fixed,
    load: &Load,
    floor: i64,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
) -> R<()> {
    // #8784: read from its carriers' height, as a step and a set-down read it.
    let fixed = &*fixed.seen_from(floor);
    let d = |a: i64, b: i64| i128::from(a - b).pow(2);
    let far = (d(from.0.x, to.0.x) + d(from.0.y, to.0.y) + d(from.0.z, to.0.z)).isqrt();
    // A turn moves its ends: counted as a quarter circle of its half length at most.
    let swing = if from.1 == to.1 {
        0
    } else {
        i128::from(load.half_length) * 2
    };
    let n = i64::try_from((far + swing) / i128::from(SWEEP_STEP) + 1).unwrap_or(i64::MAX);
    // Equal turns stay equal throughout `between`. For a level load the rotated corners
    // have zero rise, so keep their offsets and do the same checked additions at each sample.
    let offsets = if from.1 == to.1 {
        level_outline(load, (Vec3::ZERO, from.1))?
    } else {
        None
    };
    for k in 0..=n {
        let at = between(from, to, (0, n), k)?;
        let (q, band) = if let Some(corners) = &offsets {
            let mut quad = *corners;
            for v in &mut quad {
                let p = at.0.plus(Vec3::new(v[0], 0, v[1])).map_err(pose_refusal)?;
                *v = [p.x, p.z];
            }
            let middle = at.0.y + load.above - floor;
            (quad, [middle - load.half.y, middle + load.half.y])
        } else {
            outline_at(load, at, floor)?
        };
        #[cfg(test)]
        assert_eq!((q, band), outline_at(load, at, floor)?);
        if let Some(f) = fixed.hit_but(&q, band, &[]) {
            return refuse(
                "part.way-blocked",
                format!(
                    "at ({}, {}) mm, {} mm up, it meets the box at ({}, {}) mm",
                    at.0.x / 1000,
                    at.0.z / 1000,
                    band[0] / 1000,
                    f[0][0] / 1000,
                    f[0][1] / 1000
                ),
            );
        }
    }
    Ok(())
}

/// How far a load's underside may be from the top of a box and still rest on it, µm: within a millimetre (a joist on
/// the beam it slides over, [`node_bears`]); a load that far into a box from above is on it, not in it ([`depth_in`]).
pub const RESTS_ON: i64 = 1_000;

/// A set-down refused before motion because the load would tip at this spot.
pub const UNBALANCED: &str = "carry.unbalanced";

/// Whether `load`, its carry's node at `node`, rests on a fixed box: one under its outline whose top is where its
/// underside is, within [`RESTS_ON`] (a joist on the beam it slides over).
pub fn node_bears(fixed: &Fixed, load: &Load, floor: i64, node: (Vec3, Quat)) -> R<bool> {
    let (q, band) = outline_at(load, node, floor)?;
    Ok(fixed.near(bounds(&q)).into_iter().any(|k| {
        let [lo, hi] = fixed.heights[k];
        lo < hi && (hi - band[0]).abs() <= RESTS_ON && overlap(&q, &fixed.quads[k])
    }))
}

/// One step of a carry (0.135 C7): [`way`] from carriers at `from` to `to`, passing the outlines in `but`, which then
/// keeps only those the load still meets at `to`: what it began in is passed only until it is clear of it, and never
/// gone deeper into ([`no_deeper`], [`Carry::step`]).
pub fn step_way(
    fixed: &Fixed,
    load: &Load,
    from: (Xz, Xz),
    to: (Xz, Xz),
    but: &mut Vec<Quad>,
) -> R<()> {
    way(fixed, load, from, to, but)?;
    let (plan, _) = load.as_held()?;
    let now = fixed.hits(&outline(to.0, to.1, &plan));
    but.retain(|q| now.contains(q));
    Ok(())
}

/// How deep `load` is in the fixed box `f`, its carry's node at `node` (µm), in three dimensions: how far it would
/// have to move to be clear of it, the least, across any edge of the box or of the load on the plan, of how far the
/// load's own outline there (the corners of its bounds turned as it is held, about its middle over the node, which its
/// held outline bounds, [`outline_at`]) must go either way along it to clear the box, and up, how far the heights the
/// load spans as it is carried ([`Load::as_held`], the heights [`way`] reads) must go up or down to clear the box's,
/// less [`RESTS_ON`] (a load on a box's top is on it, not in it); 0 when they are apart or touch. A box that runs
/// through the load is as deep as the way out is far, not as the load is thick. The deepest of the boxes of `fixed`
/// with that outline (#5733).
pub fn depth_in(fixed: &Fixed, load: &Load, (p, q): (Vec3, Quat), f: &Quad) -> R<i64> {
    let (_, band) = load.as_held()?;
    let o = q.then(load.turn).map_err(pose_refusal)?;
    let h = load.half;
    let mut points = [[0; 2]; 8];
    for (k, c) in points.iter_mut().enumerate() {
        let s = |b: usize, v: i64| if k & b == 0 { v } else { -v };
        let v = o
            .rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
            .map_err(pose_refusal)?;
        *c = [p.x + v.x, p.z + v.z];
    }
    // Its outline's edges lie along its three sides as turned, seen from above; the box's along its own.
    let mut axes = Vec::with_capacity(7);
    for v in [
        Vec3::new(h.x, 0, 0),
        Vec3::new(0, h.y, 0),
        Vec3::new(0, 0, h.z),
    ] {
        let d = o.rotate(v).map_err(pose_refusal)?;
        axes.push([-i128::from(d.z), i128::from(d.x)]);
    }
    for i in 0..4 {
        let (a, b) = (f[i], f[(i + 1) % 4]);
        axes.push([i128::from(a[1] - b[1]), i128::from(b[0] - a[0])]);
    }
    let mut deepest = 0;
    for k in fixed.near(bounds(f)) {
        let [lo, hi] = fixed.heights[k];
        if fixed.quads[k] != *f || lo >= band[1] || hi <= band[0] {
            continue;
        }
        // Up: how far the load must go up or down to clear the box, but what a load resting on its top (or a box on the
        // load's) has; a box with no heights given spans all of them.
        let up = band[1].saturating_sub(lo).min(hi.saturating_sub(band[0])) - RESTS_ON;
        let mut least = i128::from(up.max(0));
        for a in &axes {
            let l = (a[0] * a[0] + a[1] * a[1]).isqrt();
            if l == 0 {
                continue;
            }
            let shadow = |s: &[Xz]| {
                s.iter().fold((i128::MAX, i128::MIN), |(lo, hi), v| {
                    let d = a[0] * i128::from(v[0]) + a[1] * i128::from(v[1]);
                    (lo.min(d), hi.max(d))
                })
            };
            let ((a0, a1), (b0, b1)) = (shadow(&points), shadow(f));
            least = least.min((a1 - b0).min(b1 - a0).max(0) / l);
        }
        deepest = deepest.max(i64::try_from(least).unwrap_or(i64::MAX));
    }
    Ok(deepest)
}

/// How much deeper than it began a taken load may go into a box it began in, µm: none. A take keeps its part where it
/// rested (it goes straight up and its carriers reach) and holds it there off them (#6152, [`Carry::held`]), so it
/// moves only by its carriers' common motion. Measured from the depth the carry began at, never step by step.
pub const DRIFT_SLACK: i64 = 0;

/// How much deeper than it began a load its carriers hold at their middle may go (a lift's, an unseat's: no
/// [`Carry::held`]), µm: it follows their middle, so their drift of a few millimetres moves it (#5733).
pub const CENTRED_SLACK: i64 = 5_000;

/// Whether `load`, its carry's node going from `was` to `now` as it is written (a lift's track included: where the
/// load is on the plan, not where its carriers have it; up, the heights it spans as it is carried), never goes deeper
/// into a box it began in (#5733): `began`, each box with how deep the load was in it when the carry began
/// ([`depth_in`]), at every [`SWEEP_STEP`] of the way no deeper than that and `slack` ([`Carry::slack`]). It may leave
/// the box or slide along it. Else `carry-load-blocked`, naming where. Returns how deep it is in each at `now`.
pub fn no_deeper(
    fixed: &Fixed,
    load: &Load,
    was: (Vec3, Quat),
    now: (Vec3, Quat),
    began: &[(Quad, i64)],
    slack: i64,
) -> R<Vec<i64>> {
    let mut most: Vec<i64> = began.iter().map(|b| b.1).collect();
    if began.is_empty() {
        return Ok(most);
    }
    let d = |a: i64, b: i64| i128::from(a - b).pow(2);
    let far = (d(was.0.x, now.0.x) + d(was.0.y, now.0.y) + d(was.0.z, now.0.z)).isqrt();
    let swing = if was.1 == now.1 {
        0
    } else {
        i128::from(load.half_length) * 2
    };
    let n = i64::try_from((far + swing) / i128::from(SWEEP_STEP) + 1).unwrap_or(i64::MAX);
    for k in 1..=n {
        let at = between(was, now, (0, n), k)?;
        for ((f, first), most) in began.iter().zip(most.iter_mut()) {
            let deep = depth_in(fixed, load, at, f)?;
            if deep > first.saturating_add(slack) {
                return refuse(
                    "carry-load-blocked",
                    format!(
                        "at ({}, {}) mm the load would go {deep} µm into the box at ({}, {}) mm it began in, deeper \
                         than its {first} µm and {slack} µm",
                        at.0.x / 1000,
                        at.0.z / 1000,
                        f[0][0] / 1000,
                        f[0][1] / 1000,
                    ),
                );
            }
            *most = deep;
        }
    }
    Ok(most)
}
