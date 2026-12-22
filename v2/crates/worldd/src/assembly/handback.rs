//! A level slide may leave one walking carrier with a supported end.
//! Check where that carrier could safely stop walking. The part can
//! return to a balance from there without ordering a further step.
//! This never asks for another route, a new grip or a faster walk.
use super::*;
use sim::activity::carry::{HOIST_TICK as TICK, SlideContact};

const SAMPLES: i64 = 450;
const MAX_LEG: i64 = 128;

#[track_caller]
pub(super) fn retry() -> Refusal {
    eprintln!("CHECK retry {}", std::panic::Location::caller());
    way_blocked(None,"The last holder needs a supported rest within reach. Bring the part closer along its length and ask to put again.").refusal
}

type PoseAt = (Vec3, Quat);
type Pace = (i64, i64, i64);

fn alone(f: &Fed, at: i64) -> bool {
    !f.takes
        .iter()
        .any(|(_, _, k, end)| *k <= at && end.is_none_or(|u| u > at))
}

pub(crate) type Contact<'a, T> = dyn Fn(&T, PoseAt) -> Option<SlideContact> + 'a;

/// Project onto one real top at this cut's own orientation. Clip the
/// displacement to the intersection of the hands' reach circles. One
/// candidate, using the same rounding and checks before and after a cut.
pub(crate) fn stop(surface: &SlideContact, hand: Carrier, now: PoseAt) -> Option<[i64; 2]> {
    out_of_reach(&[hand], now).ok()?;
    if surface.stable(now) {
        return Some([0, 0]);
    }
    let ([ux, uz], ring) = surface.axis(now)?;
    if ux.unsigned_abs() > 4_000_000 || uz.unsigned_abs() > 4_000_000 {
        return None;
    }
    let (mut x, mut z) = (i128::from(ux), i128::from(uz));
    let norm = x * x + z * z;
    if norm == 0 {
        return None;
    }
    let dot = ring
        .iter()
        .map(|p| {
            (i128::from(p[0]) - i128::from(now.0.x)) * x
                + (i128::from(p[1]) - i128::from(now.0.z)) * z
        })
        .sum::<i128>();
    x *= dot.signum();
    z *= dot.signum();
    let mut along = dot.abs() / 4;
    // |axis| <= 6 m and each grip starts within 700 mm. The
    // discriminant in micrometres is below 2^87.
    for grip in hand.hands.unwrap_or([hand.grip; 2]) {
        let p = now.0.plus(now.1.rotate(grip).ok()?).ok()?;
        let dx = i128::from(p.x) - i128::from(hand.feet.x);
        let dz = i128::from(p.z) - i128::from(hand.feet.z);
        let spare = i128::from(GRIP_REACH).pow(2) - dx * dx - dz * dz;
        if spare < 0 {
            return None;
        }
        let b = dx * x + dz * z;
        along = along.min((b * b + norm * spare).isqrt() - b);
    }
    let d = [
        i64::try_from(x * along / norm).ok()?,
        i64::try_from(z * along / norm).ok()?,
    ];
    let goal = (now.0.plus(Vec3::new(d[0], 0, d[1])).ok()?, now.1);
    let mut exact = hand;
    exact.hands = Some(hand.hands.unwrap_or([hand.grip; 2]));
    out_of_reach(&[exact], goal).ok()?;
    (d != [0, 0] && surface.through(now, goal)).then_some(d)
}

/// For each sole grip keep a reachable balanced contact in the same
/// support patch, or prove balance at the current point. Include any
/// interval after a further member has come and gone.
fn covered(
    surface: &SlideContact,
    carrier: Carrier,
    to: PoseAt,
    plan: &Fed,
    path: &[Vec3],
    budget: &mut i64,
) -> bool {
    let [(_, start)] = plan.lets.as_slice() else {
        return false;
    };
    for (i, &feet) in path.iter().enumerate() {
        let at = i as i64 * TICK;
        if at < *start || !alone(plan, at) {
            continue;
        }
        if *budget <= 0 {
            return false;
        }
        *budget -= 1;
        let Ok(now) = between(plan.via, to, (0, plan.slide), at) else {
            return false;
        };
        if stop(surface, Carrier { feet, ..carrier }, now).is_none() {eprintln!("CHECK missed i={i} node={now:?} feet={feet:?}");
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn admit<T>(
    t: &T,
    carriers: &[Carrier],
    contact: &Contact<T>,
    to: PoseAt,
    old: Fed,
    path: &[Vec3],
    plan: impl FnOnce(i64, Pace) -> R<(Fed, Vec<Vec3>)>,
) -> R<Fed> {
    let ([w], [(dropping, let_at)]) = (old.walks.as_slice(), old.lets.as_slice()) else {
        return Ok(old);
    };
    let (slide, via) = (old.slide, old.via);
    if carriers.len() != 2
        || *let_at <= 0
        || w.body == *dropping
        || via.0.y != to.0.y
        || ![via.1, to.1]
            .iter()
            .all(|q| matches!(q.parts(), [_, 0, _, 0]))
    {
        return Ok(old);
    }
    // A sole interval can start only on a release. Bound this scan
    // by the assignment changes even on a long existing track.
    let Some(first) = std::iter::once(*let_at)
        .chain(old.takes.iter().filter_map(|v| v.3))
        .filter(|at| *at >= *let_at && *at <= slide && alone(&old, *at))
        .min()
        .map(|at| at / TICK)
    else {
        return Ok(old);
    };
    eprintln!("CHECK old={} first={} via={:?} to={:?}",slide/TICK,first,via.1,to.1);
    if slide / TICK > MAX_LEG || old.rise / TICK > MAX_LEG {
        return Err(retry());
    }
    let walker = *carriers
        .iter()
        .find(|c| c.body == w.body)
        .ok_or_else(retry)?;
    let other = *carriers
        .iter()
        .find(|c| c.body == *dropping)
        .ok_or_else(retry)?;
    let surface = contact(t, via).ok_or_else(retry)?;
    let at = |delay| between(via, to, (0, slide), delay);
    let mut left = SAMPLES;
    let mut low = first * TICK;
    let mut high = low;
    while !surface.stable(at(high)?) {
        left -= 1;
        if high == slide {
            return Err(retry());
        }
        low = high;
        high += TICK;
    }
    while high - low > 1 {
        left -= 1;
        let mid = low.midpoint(high);
        if surface.stable(at(mid)?) {
            high = mid;
        } else {
            low = mid;
        }
    }
    let safe = at(high)?;
    let reach = |feet| out_of_reach(&[Carrier { feet, ..walker }], safe).is_ok();
    if reach(*path.get(first as usize).ok_or_else(retry)?) {
        return if covered(&surface, walker, to, &old, path, &mut left) {
            Ok(Fed{supported_feed:true,..old})
        } else {
            Err(retry())
        };
    }
    // The narrow correction covers the original handoff only.
    // No change of pace while a later receiver is holding.
    if first * TICK != *let_at {
        return Err(retry());
    }
    let len = dist(w.from, w.to);
    let gate_at =
        |d: i64| between((w.from, via.1), (w.to, via.1), (0, len), d.min(len)).map(|v| v.0);
    let (mut lo, mut hi) = (0i64, len);
    while hi - lo > 1 {
        left -= 1;
        let mid = lo.midpoint(hi);
        if reach(gate_at(mid)?) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let [(step, _)] = old.asides.as_slice() else {
        return Err(retry());
    };
    let distance = dist(step.from, step.to);
    let earliest =
        (WALK_EARLY + (distance * 1_000_000 + STEP_MOST_PACE - 1) / STEP_MOST_PACE + TICK - 1)
            / TICK;
    // Screen seven longer durations without building any tracks. Only
    // the first feasible one gets the complete admission checks.
    for ratio in 20..=26 {
        let original = slide / TICK;
        let n = original * ratio / 16;
        let span = n * TICK;
        let begin = (first - 1) * n / original;
        let end = ((first * n + original - 1) / original).min(n - 1);
        let Some(k) = ((begin + 1)..=end).find(|j| {
            left -= 1;
            between(via, to, (0, span), j * TICK).is_ok_and(|p| out_of_reach(&[other], p).is_err())
        }) else {
            continue;
        };
        // One quarter millimetre of headroom per step for the integer
        // direction and the position at which the second hand lets go.
        let speed = (((hi + k - 1) / k) * 1_000_000 / TICK + 5000).min(w.speed);
        let d = k * (speed * TICK / 1_000_000);
        left -= 1;
        let gate = gate_at(d)?;
        if !reach(gate) {
            continue;
        }
        let slower = pace(gate, w.to, span - k * TICK);
        if slower >= speed || slower <= 0 {
            continue;
        }
        left -= 1;
        let needed = gate_at(d + (earliest - 1) * (slower * TICK / 1_000_000))?;
        if dist(needed, step.from) < distance {
            continue;
        }
        left -= n + old.rise / TICK + 2;
        if left < 0 {
            return Err(retry());
        }
        let (next, line) = plan(span, (k, speed, slower)).map_err(|_| retry())?;
        if !matches!(next.lets.as_slice(),[(body,when)] if body==dropping && *when==k*TICK)
            || !matches!(next.asides.as_slice(),[(_,when)] if *when==k*TICK)
            || !matches!(next.walks.as_slice(),[a] if a.body==w.body && a.to==w.to)
            || !covered(&surface, walker, to, &next, &line, &mut left)
        {
            return Err(retry());
        }
        eprintln!("CHECK retimed={} left={left}",span/TICK); return Ok(Fed{supported_feed:true,..next});
    }
    Err(retry())
}
