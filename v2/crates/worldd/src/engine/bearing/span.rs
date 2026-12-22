//! Positive contact throughout one straight translation. Project the
//! two material outlines onto each edge normal of the top and of the
//! outline. Each axis gives an open interval of travel on which the
//! projections overlap. The union over the tops must cover [0, 1].
use sim::activity::carry::Quad;
use std::cmp::Ordering;

// Positive denominator. Only store coefficients that fit in i64, so
// comparing even the two most distant endpoints cannot overflow i128.
#[derive(Clone, Copy)]
struct At(i64, i64);

impl At {
    fn compare(self, b: Self) -> Ordering {
        (i128::from(self.0) * i128::from(b.1)).cmp(&(i128::from(b.0) * i128::from(self.1)))
    }
}

pub(super) struct Span {
    start: At,
    end: At,
}

impl Span {
    pub(super) fn contact(moving: [&Quad; 2], top: &Quad, d: [i64; 2]) -> Option<Self> {
        let (mut start, mut end) = (At(-1, 1), At(2, 1));
        for shape in moving {
            for q in [shape, top] {
                for k in 0..4 {
                    let (p, r) = (q[k], q[(k + 1) % 4]);
                    let x = i128::from(p[1].checked_sub(r[1])?);
                    let z = i128::from(r[0].checked_sub(p[0])?);
                    let project =
                        |v: [i64; 2]| (x * i128::from(v[0])).checked_add(z * i128::from(v[1]));
                    let range = |q: &Quad| {
                        let mut low = i128::MAX;
                        let mut high = i128::MIN;
                        for &point in q {
                            let v = project(point)?;
                            low = low.min(v);
                            high = high.max(v);
                        }
                        Some((low, high))
                    };
                    let (a, b) = range(top)?;
                    let (c, e) = range(shape)?;
                    // between() truncates by less than 1 µm per axis.
                    // A chord through two truncated endpoints can differ
                    // by less than 2 µm per axis. On a straight axis the
                    // steps stay on the same line and between its ends.
                    let margin = if d.contains(&0) {
                        0
                    } else {
                        2 * (x.abs() + z.abs())
                    };
                    let mut lo = a.checked_sub(e)?.checked_add(margin)?;
                    let mut hi = b.checked_sub(c)?.checked_sub(margin)?;
                    let mut speed = project(d)?;
                    if speed == 0 {
                        if lo >= 0 || hi <= 0 {
                            return None;
                        }
                        continue;
                    }
                    if speed < 0 {
                        (lo, hi, speed) =
                            (hi.checked_neg()?, lo.checked_neg()?, speed.checked_neg()?);
                    }
                    let den = i64::try_from(speed).ok()?;
                    let lower = At(i64::try_from(lo).ok()?, den);
                    let upper = At(i64::try_from(hi).ok()?, den);
                    if lower.compare(start).is_gt() {
                        start = lower;
                    }
                    if upper.compare(end).is_lt() {
                        end = upper;
                    }
                    if !start.compare(end).is_lt() {
                        return None;
                    }
                }
            }
        }
        Some(Self { start, end })
    }

    pub(super) fn covered(mut spans: Vec<Self>) -> bool {
        spans.sort_unstable_by(|a, b| a.start.compare(b.start));
        let mut far = At(0, 1);
        for span in spans {
            if !span.start.compare(far).is_lt() {
                return false;
            }
            if span.end.compare(far).is_gt() {
                far = span.end;
            }
            if far.compare(At(1, 1)).is_gt() {
                return true;
            }
        }
        false
    }
}
