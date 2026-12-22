//! A held load against the bodies of the crew that holds it (#8486). A load that leaves what it rests on goes into its
//! carriers' hands on a track. [`meets`] says whether it would go through one of them on the way, so the caller takes
//! a track that keeps clear of them, or refuses before the load moves. It reads the load's own box, lying, standing or
//! part way between, and names no kind.
use replica::ids::Id;
use replica::pose::{Quat, Vec3};

use super::{Load, R, SWEEP_STEP, Xz, between, pose_refusal};

/// How far apart the levels are at which a leaning load is read against a body, µm.
const LEVEL: i64 = 100_000;
/// How much deeper a load may read and still be no deeper: its corners are read from rounded turns, µm.
const READ: i64 = 1_000;

/// A carrier's body as its load is judged against it: where it stands on the load's ground, its radius and its
/// height, µm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    pub body: Id,
    pub feet: Vec3,
    pub radius: i64,
    pub height: i64,
}

/// The corners of `load`'s box with its carry's node at `node`; two that differ in one bit of their index are the
/// ends of an edge.
fn corners(load: &Load, node: (Vec3, Quat)) -> R<[Vec3; 8]> {
    let (slot, turn) = load.held()?;
    let q = node.1.then(turn).map_err(pose_refusal)?;
    let middle = (node.1.rotate(slot))
        .and_then(|v| node.0.plus(v))
        .and_then(|p| p.plus(q.rotate(load.middle)?))
        .map_err(pose_refusal)?;
    let mut out = [middle; 8];
    for (k, corner) in out.iter_mut().enumerate() {
        let side = |bit: usize, v: i64| if k & bit == 0 { v } else { -v };
        let h = load.half;
        *corner = q
            .rotate(Vec3::new(side(1, h.x), side(2, h.y), side(4, h.z)))
            .and_then(|v| middle.plus(v))
            .map_err(pose_refusal)?;
    }
    Ok(out)
}

/// Where the box of `corners` is cut by the level `y`: the convex outline of the cut on the plan, none when it is not
/// at that height.
fn cut(corners: &[Vec3; 8], y: i64) -> Vec<Xz> {
    let mut at: Vec<Xz> = Vec::with_capacity(12);
    for k in 0..8 {
        for bit in [1, 2, 4].into_iter().filter(|b| k & b == 0) {
            let (a, b) = (corners[k], corners[k | bit]);
            if a.y.min(b.y) > y || a.y.max(b.y) < y {
                continue;
            }
            if a.y == b.y {
                at.extend([[a.x, a.z], [b.x, b.z]]);
                continue;
            }
            let part = |u: i64, v: i64| {
                u + (i128::from(v - u) * i128::from(y - a.y) / i128::from(b.y - a.y)) as i64
            };
            at.push([part(a.x, b.x), part(a.z, b.z)]);
        }
    }
    hull(at)
}

fn hull(mut at: Vec<Xz>) -> Vec<Xz> {
    at.sort_unstable();
    at.dedup();
    if at.len() < 3 {
        return at;
    }
    // The convex outline, one side of it and then the other.
    let mut out: Vec<Xz> = Vec::with_capacity(at.len() + 1);
    for back in [false, true] {
        let start = out.len();
        for k in 0..at.len() {
            let p = at[if back { at.len() - 1 - k } else { k }];
            while out.len() >= start + 2 && turns(out[out.len() - 2], out[out.len() - 1], p) <= 0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// Which way `p` is off the line from `a` to `b`: the cross product, 0 on it.
fn turns(a: Xz, b: Xz, p: Xz) -> i128 {
    let wide = i128::from;
    wide(b[0] - a[0]) * wide(p[1] - a[1]) - wide(b[1] - a[1]) * wide(p[0] - a[0])
}

/// How far `p` is outside the convex outline `q` on the plan, µm: negative inside it, by how far it is from the
/// nearest side.
fn outside(q: &[Xz], p: Xz) -> i64 {
    let wide = |v: i64| i128::from(v);
    let mut inside = [q.len() > 2; 2];
    let mut near_side = i128::MAX;
    let mut near = i128::MAX;
    for i in 0..q.len() {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        let (dx, dz) = (wide(b[0] - a[0]), wide(b[1] - a[1]));
        let (px, pz) = (wide(p[0] - a[0]), wide(p[1] - a[1]));
        let l2 = (dx * dx + dz * dz).max(1);
        let cross = turns(a, b, p);
        inside[0] &= cross >= 0;
        inside[1] &= cross <= 0;
        near_side = near_side.min(cross.abs() / l2.isqrt());
        // The nearest point of the side, and how far `p` is from it.
        let t = (px * dx + pz * dz).clamp(0, l2);
        let (cx, cz) = (dx * t / l2, dz * t / l2);
        near = near.min(((px - cx).pow(2) + (pz - cz).pow(2)).isqrt());
    }
    let d = if inside[0] || inside[1] {
        -near_side
    } else {
        near
    };
    i64::try_from(d).unwrap_or(i64::MAX)
}

/// How deep `load` is in `holder`'s body with its carry's node at `node` (on the holder's ground, µm): 0 when it is
/// wholly above or below the body or beside it. A leaning load is read at every [`LEVEL`] of the body it reaches.
pub fn depth(load: &Load, node: (Vec3, Quat), holder: &Stands) -> R<i64> {
    box_depth(corners(load, node)?, holder)
}

pub fn box_depth(c: [Vec3; 8], holder: &Stands) -> R<i64> {
    read_depth(c, holder, false)
}

fn read_depth(c: [Vec3; 8], holder: &Stands, witness: bool) -> R<i64> {
    let (low, high) = c
        .iter()
        .fold((i64::MAX, i64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
    let (from, to) = (
        low.max(holder.feet.y),
        high.min(holder.feet.y + holder.height),
    );
    // A load of no thickness is still one at its height.
    if to < from || (to == from && high > low) {
        return Ok(0);
    }
    // Every corner on the plan is on the far side of a line beside the body: most of a track.
    let feet = [holder.feet.x, holder.feet.z];
    let off = |f: &dyn Fn(&Vec3) -> i64| c.iter().map(f).min().unwrap_or(0) >= holder.radius;
    if off(&|p| p.x - feet[0])
        || off(&|p| feet[0] - p.x)
        || off(&|p| p.z - feet[1])
        || off(&|p| feet[1] - p.z)
    {
        return Ok(0);
    }
    // One that stands or lies has one outline at every height.
    let level = c.iter().all(|p| (p.y - low).min(high - p.y) <= 2);
    let n = if level { 0 } else { (to - from) / LEVEL + 1 };
    let mut deep = 0;
    for k in 0..=n {
        let y = match level {
            // The ordinary read uses the middle of the entire box.
            // A witness must actually lie between the shrunken caps.
            true if witness => from.midpoint(to),
            true => low.midpoint(high),
            false => from + (to - from) * k / n,
        };
        let q = cut(&c, y);
        if !q.is_empty() {
            deep = deep.max(holder.radius - outside(&q, feet));
        }
    }
    Ok(deep)
}

/// The first of `holders` whose body `load` would be deeper in as its node goes along `track` (each leg straight, its
/// turn blended, as [`between`] has it) than it is where the track begins, and how deep at most, µm; none when it goes
/// no deeper into any of them. A load that touches or overlaps a carrier where it rests (a standing frame held at its
/// edges) may stay so or come away, never go further in. Read at both ends of a leg and at every [`SWEEP_STEP`] the
/// load's farthest corner moves, so no body, wider than that step, is passed between two reads.
pub fn meets(load: &Load, track: &[(Vec3, Quat)], holders: &[Stands]) -> R<Option<(Id, i64)>> {
    let Some(first) = track.first() else {
        return Ok(None);
    };
    for h in holders {
        let began = depth(load, *first, h)?;
        let mut worst = began;
        for leg in track.windows(2) {
            let (from, to) = (leg[0], leg[1]);
            let n = reads(load, from, to)?;
            for k in 1..=n {
                worst = worst.max(depth(load, between(from, to, (0, n), k)?, h)?);
            }
        }
        if worst > began + READ {
            return Ok(Some((h.body, worst)));
        }
    }
    Ok(None)
}

/// How many times the way from `from` to `to` is read.
fn reads(load: &Load, from: (Vec3, Quat), to: (Vec3, Quat)) -> R<i64> {
    Ok(corner_reads(
        corners(load, from)?,
        corners(load, to)?,
        from.1 != to.1,
    ))
}
fn corner_reads(a: [Vec3; 8], b: [Vec3; 8], turn: bool) -> i64 {
    let mut far = 0;
    for (a, b) in a.into_iter().zip(b) {
        let d = |u: i64, v: i64| (i128::from(u) - i128::from(v)).pow(2);
        let d = (d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)).isqrt();
        far = far.max(i64::try_from(d).unwrap_or(i64::MAX));
    }
    // A turn's corners go round an arc longer than its chord: twice as many reads when it turns.
    let turns = if turn { 2 } else { 1 };
    (far / SWEEP_STEP + 1).saturating_mul(turns)
}

// Like the material sweep, allow for the arc between the two samples. Relative
// translation is linear, so a bound at both ends covers the whole chord.
pub fn arc_excess(a: Quat, b: Quat, radius: i128) -> i128 {
    use replica::pose::{NORM_TOLERANCE, UNIT};
    if a == b {
        return 0;
    }
    let cos: i128 = a
        .parts()
        .into_iter()
        .zip(b.parts())
        .map(|(u, v)| i128::from(u) * i128::from(v))
        .sum();
    let norm = i128::from(UNIT).pow(2) + NORM_TOLERANCE;
    (radius * (norm - cos.abs() + 16 * i128::from(UNIT)) + norm - 1) / norm
}

// Compare with the closest point on each hull edge without rounding it
// back to a whole micron. Relative coordinates below 2^31 keep a cross
// product below 2^63. Its square and (radius * length)^2 fit in i128.
fn clears_radius(points: impl Iterator<Item = Xz>, feet: Xz, radius: i64) -> Option<bool> {
    if !(0..1 << 30).contains(&radius) {
        return None;
    }
    let mut q = Vec::new();
    for [x, z] in points {
        let d = [x.checked_sub(feet[0])?, z.checked_sub(feet[1])?];
        if d.iter().any(|x| x.unsigned_abs() >= 1 << 31) {
            return None;
        }
        q.push(d);
    }
    let polygon = hull(q);
    let r2 = i128::from(radius).pow(2);
    let mut outside = polygon.len() < 3;
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let [x, z] = a.map(i128::from);
        let [u, v] = b.map(i128::from);
        let (dx, dz) = (u - x, v - z);
        let cross = x * v - z * u;
        outside |= cross < 0;
        let t = -x * dx - z * dz;
        let len = dx * dx + dz * dz;
        let inside = if t <= 0 {
            x * x + z * z < r2
        } else if t >= len {
            u * u + v * v < r2
        } else {
            cross * cross < r2 * len
        };
        if inside {
            return Some(false);
        }
    }
    Some(!polygon.is_empty() && outside)
}

// Once clear, guard the space between readings too. In the holder's
// frame a straight translation sweeps the convex hull of both boxes.
// A turning corner can also bow outside its chord. Use four times
// the ordinary turn allowance for the nonuniform quaternion blend.
fn swept_clear(
    a: [Vec3; 8],
    b: [Vec3; 8],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    holder: &Stands,
    rounded: i64,
) -> Option<bool> {
    let mut pad = rounded;
    if from.1 != to.1 {
        let mut radius = 0;
        for corner in a {
            let v = corner.minus(from.0).ok()?;
            radius =
                radius.max(i128::from(v.x).abs() + i128::from(v.y).abs() + i128::from(v.z).abs());
        }
        // For aligned unit endpoints a,b, v=(1-t)a+tb. Rotation's
        // quadratic numerator Q(v) differs from the linear chord
        // by -t(1-t)Q(a-b). Dividing by |v|² adds at most the same
        // norm again, so the bow is at most (1-a.b) times radius.
        // Allow also for the rounded substep poses and transforms.
        pad = rounded.checked_add(i64::try_from(4 * arc_excess(from.1, to.1, radius)).ok()?)?;
    }
    let all = || a.iter().chain(&b);
    if all().all(|p| p.y < holder.feet.y - pad)
        || all().all(|p| p.y > holder.feet.y + holder.height + pad)
    {
        return Some(true);
    }
    clears_radius(
        all().map(|p| [p.x, p.z]),
        [holder.feet.x, holder.feet.z],
        holder.radius.checked_add(pad)?,
    )
}

// In the box's frame the feet are an inverse turn of a line. On any
// prefix of one read interval, bound the bow away from the chord by
// m*u*(1-u), u from zero to one on the prefix. With the quaternion
// chord d <= 1/4, the squared length before normalizing is >= 63/64.
// Angular speed <= (128/63)d and acceleration <= 2(64/63)^2 d³,
// so half the second derivative is bounded by 3d²r + 3d*travel.
// The cylinder's axis can swing too. Its speed is at most three
// times the horizontal quaternion component of the relative turn.
// Transport both endpoint cylinders to that axis before interpolating.
// Each contributes at most that speed times its extent times u*(1-u).
fn turn_margin((p, a): (Vec3, Quat), (q, b): (Vec3, Quat), n: i64, body: &Stands) -> Option<i64> {
    use replica::pose::UNIT;
    if a == b {
        return Some(0);
    }
    let one = i128::from(UNIT);
    let chord = |sign: i128| {
        a.parts()
            .into_iter()
            .zip(b.parts())
            .map(|(x, y)| (i128::from(x) - sign * i128::from(y)).abs())
            .sum::<i128>()
    };
    let d = chord(1).min(chord(-1)) + 16;
    if d > one / 4 {
        return None;
    }
    let [_, x, _, z] = b.then(super::inverse(a).ok()?).ok()?.parts();
    let tilt = i128::from(x).abs() + i128::from(z).abs() + 8;
    let length = |v: Vec3| i128::from(v.x).abs() + i128::from(v.y).abs() + i128::from(v.z).abs();
    let r = length(p).max(length(q));
    let travel = length(q.minus(p).ok()?);
    let extent = i128::from(body.height) + i128::from(body.radius);
    let k = one * i128::from(n);
    let bow = 3 * d * (d * r + one * travel) / (k * k);
    let axis = 6 * tilt * extent / k;
    // Include integer position, section, and composed turn rounding.
    i64::try_from(bow + axis + 32 + 64 * (r + extent) / one).ok()
}

// Do not infer the size of local transforms from a small world
// footprint. The load origin in its slot and a box centre could cancel.
// The greatest node-to-corner distance plus the slot offset bounds
// every local corner distance. For a solid row this also bounds both
// its horizontal centre and the corner offset from that centre, since
// opposite horizontal half-axes occur at both heights.
// A quaternion product rounds by <= 1 unit in norm. With two products
// (slot and row), the orientation error in a rotated point is below
// 16 units per local radius. Cover both endpoints and an interior
// point, plus rounding to whole micrometres after each rotation.
fn transform_margin(slot: Vec3, origin: Vec3, corners: &[Vec3; 8]) -> Option<i64> {
    let length = |v: Vec3| i128::from(v.x).abs() + i128::from(v.y).abs() + i128::from(v.z).abs();
    let mut radius = 0;
    for corner in corners {
        radius = radius.max(length(corner.minus(origin).ok()?));
    }
    // Three i64 components from each vector, widened before summing.
    let local = length(slot) + radius;
    i64::try_from(12 + 64 * local / i128::from(replica::pose::UNIT)).ok()
}

/// A step of an already held box, read relative to each carrier's
/// own displacement. Use the same levels and read spacing as a lift.
/// Once clear, even a sub-millimetre overlap is a new contact. At the
/// endpoint no rounding allowance can accumulate over successive steps.
pub fn keeps_clear(
    track: [(Vec3, Quat); 2],
    holder: Stands,
    feet: Vec3,
    slot: Vec3,
    shape: impl Fn(Vec3, Quat) -> Option<[Vec3; 8]>,
) -> Option<bool> {
    let [(p, a), (q, b)] = track;
    let from = (p.minus(holder.feet).ok()?, a);
    let to = (q.minus(feet).ok()?, b);
    let holder = Stands {
        feet: Vec3::ZERO,
        ..holder
    };
    let a = shape(from.0, from.1)?;
    let b = shape(to.0, to.1)?;
    // Reject outlying rows before distances or interval counts.
    let bounded = |p: &Vec3| [p.x, p.y, p.z].iter().all(|v| v.unsigned_abs() < 1 << 30);
    if !a.iter().chain(&b).chain([&from.0, &to.0]).all(bounded) {
        return None;
    }
    let began = box_depth(a, &holder).ok()?;
    let end = box_depth(b, &holder).ok()?;
    if end > began {
        return Some(false);
    }
    if from == to {
        return Some(true);
    }
    let n = corner_reads(a, b, from.1 != to.1);
    // At most 128 intervals. A farthest corner chord of 6.4 m
    // (3.2 m when turning) already exceeds that limit.
    if n > 128 {
        return None;
    }
    let rounded = if from.1 == to.1 {
        0
    } else {
        transform_margin(slot, from.0, &a)?.max(transform_margin(slot, to.0, &b)?)
    };
    let margin = turn_margin(from, to, n, &holder)?.checked_add(rounded)?;
    let mut last = (from, a, began);
    for k in 1..=n {
        let next = between(from, to, (0, n), k).ok()?;
        let corners = if k == n { b } else { shape(next.0, next.1)? };
        let at = if k == n {
            end
        } else {
            box_depth(corners, &holder).ok()?
        };
        if at > last.2
            || (last.2 == 0 && !swept_clear(last.1, corners, last.0, next, &holder, rounded)?)
        {
            return Some(false);
        }
        if last.2 > 0 && margin > 0 {
            // One point of contact strictly inside both height caps
            // and the radius by m. Interpolating it with any later
            // contact in this interval leaves (1-u)*m of room for
            // the bow above. Thus there was no intervening clearance.
            if margin >= holder.radius || margin >= holder.height / 2 {
                return Some(false);
            }
            let inside = Stands {
                feet: Vec3::new(0, margin, 0),
                height: holder.height - 2 * margin,
                radius: holder.radius - margin,
                ..holder
            };
            if read_depth(last.1, &inside, true).ok()? <= 2 {
                return Some(false);
            }
        }
        last = (next, corners, at);
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holder(x: i64, z: i64) -> Stands {
        Stands {
            body: Id::new(replica::ids::Scope([7; 16]), 1).expect("an id"),
            feet: Vec3::new(x, 0, z),
            radius: 280_000,
            height: 1_750_000,
        }
    }

    /// B9's 2 m board, 0.3 m wide, lying along x at the origin.
    fn node(x: i64, y: i64, z: i64) -> (Vec3, Quat) {
        (Vec3::new(x, y, z), Quat::IDENTITY)
    }

    #[test]
    fn i9422_wraparound_tilt_and_a_thin_box_taller_than_the_carrier() {
        let body = holder(0, 0);
        let yaw = |angle| Quat::from_yaw_mdeg(angle).unwrap();
        let p = Vec3::new(0, 2_000_000, 0);
        let test = |a, b| {
            keeps_clear([(p, a), (p, b)], body, body.feet, Vec3::ZERO, |p, q| {
                replica::kinds::solid::corners(Vec3::ZERO, Vec3::new(4_000, 1_500_000, 4_000), p, q)
                    .ok()
            })
        };
        // The middle is above the head. An actual section below it is inside.
        assert_eq!(test(yaw(179_999), yaw(180_001)), Some(true));
        let [w, _, x, _] = yaw(50).parts();
        let tilted = Quat::new(w, x, 0, 0).unwrap();
        let upright = (Vec3::ZERO, yaw(0));
        let side = turn_margin(upright, (Vec3::ZERO, tilted), 1, &body).unwrap();
        assert!(side > turn_margin(upright, (Vec3::ZERO, yaw(50)), 1, &body).unwrap());
        assert_eq!(test(yaw(0), yaw(90_000)), None);
        let clear = Vec3::new(800_000, 0, 0);
        assert_eq!(
            keeps_clear(
                [upright, (Vec3::ZERO, tilted)],
                holder(800_000, 0),
                clear,
                Vec3::ZERO,
                |p, q| replica::kinds::solid::corners(
                    Vec3::ZERO,
                    Vec3::new(5_000, 1_500_000, 5_000),
                    p,
                    q
                )
                .ok()
            ),
            Some(true)
        );
    }

    #[test]
    fn i9422_a_rotating_contact_needs_room_inside_both_height_caps_and_the_radius() {
        let q = Quat::from_yaw_mdeg(37_000).unwrap();
        let next = Quat::from_yaw_mdeg(37_001).unwrap();
        let test = |x, y| {
            let p = Vec3::new(x, y, 0);
            keeps_clear(
                [(p, q), (p, next)],
                holder(0, 0),
                Vec3::ZERO,
                Vec3::ZERO,
                |p, q| {
                    replica::kinds::solid::corners(Vec3::ZERO, Vec3::new(5_000, 5_000, 5_000), p, q)
                        .ok()
                },
            )
        };
        assert_eq!(test(0, 600_000), Some(true));
        assert_eq!(test(0, -4_999), Some(false));
        assert_eq!(test(0, 1_754_999), Some(false));
        assert_eq!(test(0, 1_756_000), Some(true));
        assert_eq!(test(286_979, 600_000), Some(false));
        assert_eq!(test(287_100, 600_000), Some(true));
    }

    #[test]
    fn i9422_large_opposing_offsets_do_not_hide_their_rounding() {
        let check = |slot_x: i64, x, turn| {
            let q = Quat::from_yaw_mdeg(turn).unwrap();
            let p = Vec3::new(x, 600_000, 0);
            let slot = Vec3::new(slot_x, 0, 0);
            keeps_clear(
                [(p, Quat::IDENTITY), (p, q)],
                holder(0, 0),
                Vec3::ZERO,
                slot,
                |p, q| {
                    let at = p.plus(q.rotate(slot).ok()?).ok()?;
                    replica::kinds::solid::corners(
                        Vec3::new(-slot_x, 0, 0),
                        Vec3::new(5_000, 5_000, 5_000),
                        at,
                        q,
                    )
                    .ok()
                },
            )
        };
        assert_eq!(check(0, 285_060, 1), Some(true));
        let far = 200_000_000_000;
        assert_eq!(check(far, 285_060, 1), Some(false));
        assert_eq!(check(far, 320_000, 1), Some(true));
        assert_eq!(check(far, 285_060, 0), Some(true));
    }

    #[test]
    fn i9422_a_diagonal_tangent_and_a_submicron_intrusion() {
        let clear = |points: [Xz; 2]| clears_radius(points.into_iter(), [0, 0], 280_000);
        assert_eq!(clear([[128_000, 254_000], [208_000, 194_000]]), Some(true));
        // Closest approach 279999 + 9/13 microns.
        assert_eq!(clear([[-12_408, 308_503], [227_592, 208_503]]), Some(false));
        assert_eq!(clear([[227_592, 208_503], [-12_408, 308_503]]), Some(false));
        assert_eq!(clear([[i64::MAX, 0], [0, i64::MIN]]), None);
        assert_eq!(
            clears_radius(
                [
                    [-500_000, -500_000],
                    [500_000, -500_000],
                    [500_000, 500_000],
                    [-500_000, 500_000]
                ]
                .into_iter(),
                [0, 0],
                280_000
            ),
            Some(false)
        );
    }

    #[test]
    fn i9422_between_two_clear_readings_a_short_step_can_cross_the_radius() {
        let body = holder(0, 0);
        let check = |z| {
            keeps_clear(
                [node(-20_000, 600_000, z), node(20_000, 600_000, z)],
                body,
                body.feet,
                Vec3::ZERO,
                |p, q| {
                    replica::kinds::solid::corners(Vec3::ZERO, Vec3::new(5_000, 5_000, 5_000), p, q)
                        .ok()
                },
            )
        };
        // 40 mm is shorter than one ordinary read. Both ends are clear.
        assert_eq!(check(284_800), Some(false));
        assert_eq!(check(285_000), Some(true));
    }

    #[test]
    fn i9422_check_relative_motion_even_at_the_last_micron_and_bound_the_turn_work() {
        let body = holder(0, 0);
        let check = |z, end, feet| {
            keeps_clear(
                [node(0, 600_000, z), node(0, 600_000, end)],
                body,
                Vec3::new(0, 0, feet),
                Vec3::ZERO,
                |p, q| {
                    replica::kinds::solid::corners(
                        Vec3::ZERO,
                        Vec3::new(1_000_000, 50_000, 150_000),
                        p,
                        q,
                    )
                    .ok()
                },
            )
        };
        assert_eq!(check(350_000, 350_000, 1), Some(false));
        assert_eq!(check(350_000, 420_000, 70_000), Some(true));
        assert_eq!(check(350_000, 430_000, 0), Some(true));
        assert_eq!(check(430_000, 430_000, 1), Some(false));
        assert_eq!(check(450_000, 6_850_000, 0), None);
    }

    #[test]
    fn a_load_straight_up_beside_a_body_meets_nobody_and_one_brought_across_it_does() {
        let load = Load::board();
        let beside = holder(500_000, 450_000);
        // Straight up from the floor to carrying height, 450 mm beside the body: 20 mm clear of it throughout.
        let up = meets(&load, &[node(0, 0, 0), node(0, 1_050_000, 0)], &[beside]).unwrap();
        assert_eq!(up, None);
        // Brought 450 mm across, onto the line the body stands on: its outline over the body's middle.
        let across = meets(
            &load,
            &[node(0, 0, 0), node(0, 1_050_000, 450_000)],
            &[beside],
        )
        .unwrap();
        let (who, deep) = across.expect("it meets the body");
        assert_eq!(who, beside.body);
        assert_eq!(
            deep,
            280_000 + 150_000,
            "the body's radius and half the board's width"
        );
    }

    #[test]
    fn a_load_over_a_bodys_head_meets_nobody_until_it_comes_down_onto_it() {
        let load = Load::board();
        let under = holder(0, 0);
        // Wholly above the body: 2 m up, moved along over its head.
        let over = meets(
            &load,
            &[node(-500_000, 2_000_000, 0), node(500_000, 2_000_000, 0)],
            &[under],
        );
        assert_eq!(over.unwrap(), None);
        let down = meets(
            &load,
            &[node(0, 2_000_000, 0), node(0, 1_050_000, 0)],
            &[under],
        );
        assert!(down.unwrap().is_some(), "down onto the body under it");
    }

    #[test]
    fn a_load_already_in_a_body_may_stay_or_come_away_never_go_further_in() {
        let load = Load::board();
        // 100 mm off the board's side: 180 mm inside its outline's reach of the body.
        let close = holder(0, 250_000);
        assert_eq!(depth(&load, node(0, 500_000, 0), &close).unwrap(), 180_000);
        let up = meets(
            &load,
            &[node(0, 500_000, 0), node(0, 1_050_000, 0)],
            &[close],
        );
        assert_eq!(up.unwrap(), None, "straight up: no deeper");
        let away = meets(
            &load,
            &[node(0, 500_000, 0), node(0, 500_000, -300_000)],
            &[close],
        );
        assert_eq!(away.unwrap(), None, "away from it");
        let nearer = meets(
            &load,
            &[node(0, 500_000, 0), node(0, 500_000, 100_000)],
            &[close],
        );
        assert!(nearer.unwrap().is_some(), "further in");
    }

    /// The entry of a load that stands on its end, held at two grips up its length (a rack's frame, a timber bent).
    fn standing(wide: i64, tall: i64, deep: i64, grips: [i64; 2]) -> Load {
        let entry = replica::rules::json::parse(&format!(
            r#"{{"geometry":{{"bounds_mm":[{wide},{tall},{deep}]}},"points":{{
                "low":{{"role":"grip","at_mm":[0,{},0]}},"high":{{"role":"grip","at_mm":[0,{},0]}}}}}}"#,
            grips[0], grips[1]
        ));
        Load::of(&entry.expect("an entry")).expect("a load")
    }

    /// A 3.6 m frame turned flat between its two carriers is read as it leans: from beyond its ends it comes down
    /// clear of both, and 300 mm nearer it comes down on them.
    #[test]
    fn a_leaning_load_is_measured_as_it_leans() {
        use super::super::Carry;
        let load = standing(1_219, 3_658, 76, [319, 3_339]);
        let [b, f] = load.places();
        let at = |d: i64| Vec3::new(d, 0, 0);
        let to = Carry::pose_at(at(f), at(b), load.carried).unwrap();
        let from = load.lying((Vec3::ZERO, Quat::IDENTITY)).unwrap();
        let stand = |feet| Stands {
            feet,
            ..holder(0, 0)
        };
        let clear = [f, b].map(|d| stand(at(d)));
        assert_eq!(meets(&load, &[from, to], &clear).unwrap(), None);
        let near = [f - 300_000, b + 300_000].map(|d| stand(at(d)));
        let (_, deep) = meets(&load, &[from, to], &near).unwrap().expect("on them");
        // Its end is 340 mm short of where they should stand, so 40 mm short of here: a body's radius less that.
        assert!((240_000..=280_000).contains(&deep), "{deep}");
    }

    /// A track of legs is judged against where it begins, not where each leg does.
    #[test]
    fn a_track_that_goes_round_a_body_meets_nobody_and_a_later_leg_through_it_does() {
        let load = Load::board();
        let body = holder(0, 450_000);
        let (low, over) = (node(0, 0, 0), node(0, 1_900_000, 0));
        let past = [low, over, node(0, 1_900_000, 900_000)];
        assert_eq!(meets(&load, &past, &[body]).unwrap(), None, "over its head");
        let down = [
            low,
            over,
            node(0, 1_900_000, 450_000),
            node(0, 1_050_000, 450_000),
        ];
        assert!(meets(&load, &down, &[body]).unwrap().is_some());
        assert_eq!(meets(&load, &down, &[]).unwrap(), None);
        assert_eq!(meets(&load, &[], &[body]).unwrap(), None);
    }
}
