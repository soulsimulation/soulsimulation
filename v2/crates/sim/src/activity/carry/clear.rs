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
    let c = corners(load, node)?;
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

/// #9423: the first of a held load's `holders` whose body one step of its crew would take it deeper into than it was
/// when that holder was first read (`began`, kept by the carry: each holder and how deep the load was in it then), and
/// how deep, µm; none when the step takes it no deeper into any of them. `node`: where the load's node is before the
/// step and after it. Each holder: its body where it stands before the step and after it. The way between is read as
/// [`meets`] reads a track, the node and each foot going straight from one end to the other, at least twice. The
/// allowance for rounded turns ([`READ`]) is from where each holder began, once, never from the step before: steps
/// that each go a little deeper do not add up. A holder not read before is read where it stands before the step, and
/// one no longer of the crew is forgotten. A load already deeper in a holder than that as the step begins may stay
/// so or come away.
pub fn step_meets(
    load: &Load,
    node: [(Vec3, Quat); 2],
    holders: &[[Stands; 2]],
    began: &mut Vec<(Id, i64)>,
) -> R<Option<(Id, i64)>> {
    began.retain(|(b, _)| holders.iter().any(|h| h[0].body == *b));
    let mut reads_of_way = None;
    for [was, next] in holders {
        let known = began.iter().find(|(b, _)| *b == was.body).map(|b| b.1);
        // Nothing moved: nothing is read (a crew that stands, most ticks of most carries).
        if known.is_some() && node[0] == node[1] && was.feet == next.feet {
            continue;
        }
        let from = match known {
            Some(deep) => deep,
            None => {
                let deep = depth(load, node[0], was)?;
                began.push((was.body, deep));
                deep
            }
        };
        // The load and the holder moved as one (the same way, no turn, but for a µm or two of rounding): it is no
        // deeper on the way than at the step's end, which is read alone.
        let moved = |a: Vec3, b: Vec3| [b.x - a.x, b.y - a.y, b.z - a.z];
        let as_one = node[0].1 == node[1].1
            && (moved(node[0].0, node[1].0).into_iter())
                .zip(moved(was.feet, next.feet))
                .all(|(u, v)| (u - v).abs() <= 2);
        let n = match (as_one, reads_of_way) {
            (true, _) => 1,
            (false, Some(n)) => n,
            (false, None) => *reads_of_way.insert(reads(load, node[0], node[1])?.max(2)),
        };
        let part = |a: i64, b: i64, k: i64| {
            a + i64::try_from(i128::from(b - a) * i128::from(k) / i128::from(n)).unwrap_or(0)
        };
        // One already deeper than it began (set so by something that is no step of its crew) may still stand or come
        // away: it is held to where it is, read only when a read is past what it began at.
        let mut here = None;
        for k in 1..=n {
            let stands = Stands {
                feet: Vec3::new(
                    part(was.feet.x, next.feet.x, k),
                    part(was.feet.y, next.feet.y, k),
                    part(was.feet.z, next.feet.z, k),
                ),
                ..*next
            };
            let deep = depth(load, between(node[0], node[1], (0, n), k)?, &stands)?;
            if deep > from + READ {
                let here = match here {
                    Some(d) => d,
                    None => *here.insert(depth(load, node[0], was)?),
                };
                if deep > here {
                    return Ok(Some((was.body, deep)));
                }
            }
        }
    }
    Ok(None)
}

/// How many times the way from `from` to `to` is read.
fn reads(load: &Load, from: (Vec3, Quat), to: (Vec3, Quat)) -> R<i64> {
    let mut far = 0;
    for (a, b) in corners(load, from)?.into_iter().zip(corners(load, to)?) {
        let d = |u: i64, v: i64| (i128::from(u) - i128::from(v)).pow(2);
        let d = (d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)).isqrt();
        far = far.max(i64::try_from(d).unwrap_or(i64::MAX));
    }
    // A turn's corners go round an arc longer than its chord: twice as many reads when it turns.
    let turns = if from.1 == to.1 { 1 } else { 2 };
    Ok((far / SWEEP_STEP + 1).saturating_mul(turns))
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
