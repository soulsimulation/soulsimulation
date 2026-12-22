//! A level slide may leave one walking carrier with a supported end.
//! Check where that carrier could safely stop walking. The part can
//! return to a balance from there without ordering a further step.
//! This never asks for another route, a new grip or a faster walk.
use super::*;
use sim::activity::carry::{HOIST_TICK as TICK, borne_at_top, outline_at, overlap};

const SAMPLES: i64 = 450;
const MAX_LEG: i64 = 128;

pub(super) fn retry() -> Refusal {
    way_blocked(None,"The last holder needs a supported rest within reach. Bring the part closer along its length and ask to put again.").refusal
}

type PoseAt = (Vec3, Quat);
type Pace = (i64, i64, i64);

fn alone(f: &Fed, at: i64) -> bool {
    !f.takes
        .iter()
        .any(|(_, _, k, end)| *k <= at && end.is_none_or(|u| u > at))
}

/// The load in the scene has whole-mm half-sides. Require balance
/// both before and after that rounding, even for a half-mm edge.
struct SurfaceAt<'a> {
    fixed: &'a Fixed,
    load: &'a Load,
    floor: i64,
}

impl SurfaceAt<'_> {
    fn stable(&self, at: PoseAt) -> bool {
        let Ok((q, band)) = outline_at(self.load, at, self.floor) else {
            return false;
        };
        if !borne_at_top(self.fixed, band[0], q) {
            return false;
        }
        let mut smaller = *self.load;
        smaller.half.x -= smaller.half.x % 1000;
        smaller.half.z -= smaller.half.z % 1000;
        if smaller.half == self.load.half {
            return true;
        }
        outline_at(&smaller, at, self.floor)
            .is_ok_and(|(q, _)| borne_at_top(self.fixed, band[0], q))
    }

    fn bears_between(&self, from: PoseAt, to: PoseAt) -> bool {
        let Ok((a, band)) = outline_at(self.load, from, self.floor) else {
            return false;
        };
        let Ok((b, _)) = outline_at(self.load, to, self.floor) else {
            return false;
        };
        self.fixed
            .quads
            .iter()
            .zip(&self.fixed.heights)
            .any(|(q, [lo, hi])| lo < hi && *hi == band[0] && overlap(&a, q) && overlap(&b, q))
    }
}

/// For each sole grip keep a reachable balanced contact in the same
/// support patch, or prove balance at the current point. Include any
/// interval after a further member has come and gone.
fn covered(
    surface: &SurfaceAt<'_>,
    carrier: Carrier,
    to: PoseAt,
    plan: &Fed,
    path: &[Vec3],
    safe: PoseAt,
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
        let goal = (safe.0, now.1);
        let hand = Carrier { feet, ..carrier };
        if out_of_reach(&[hand], goal).is_ok()
            && surface.stable(goal)
            && surface.bears_between(now, goal)
        {
            continue;
        }
        if !surface.stable(now) {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn admit<T>(
    t: &T,
    feed: &Feed<T>,
    carriers: &[Carrier],
    from: Vec3,
    to: PoseAt,
    old: Fed,
    path: &[Vec3],
    plan: impl FnOnce(i64, Pace) -> R<(Fed, Vec<Vec3>)>,
) -> R<Fed> {
    let ([w], [(dropping, let_at)], Some(load)) =
        (old.walks.as_slice(), old.lets.as_slice(), feed.load)
    else {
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
    let fixed = (feed.reads)(t).fixed.ok_or_else(retry)?;
    let surface = SurfaceAt {
        fixed: &fixed,
        load,
        floor: from.y - load.carried,
    };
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
        return if covered(&surface, walker, to, &old, path, safe, &mut left) {
            Ok(old)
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
            || !covered(&surface, walker, to, &next, &line, safe, &mut left)
        {
            return Err(retry());
        }
        return Ok(next);
    }
    Err(retry())
}
