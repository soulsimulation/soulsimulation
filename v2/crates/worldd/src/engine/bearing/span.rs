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
                    if a == b || c == e {
                        return None;
                    }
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

    // Open intervals that merely touch leave an unborne point. Values
    // outside [0,1] only matter as witnesses for the two endpoints.
    fn union(mut spans: Vec<Self>) -> Vec<Self> {
        spans.retain(|s| s.end.0 > 0 && s.start.0 < s.start.1);
        spans.sort_unstable_by(|a, b| a.start.compare(b.start));
        let mut result: Vec<Self> = Vec::new();
        for mut s in spans {
            if s.start.0 < 0 {
                s.start = At(-1, 1);
            }
            if s.end.0 > s.end.1 {
                s.end = At(2, 1);
            }
            if let Some(last) = result.last_mut()
                && s.start.compare(last.end).is_lt()
            {
                if s.end.compare(last.end).is_gt() {
                    last.end = s.end;
                }
            } else {
                result.push(s);
            }
        }
        result
    }
    pub(super) fn covered(spans: Vec<Self>) -> bool {
        Self::union(spans)
            .first()
            .is_some_and(|s| s.start.0 < 0 && s.end.0 > s.end.1)
    }
    // Do not trade an existing positive contact for a different one,
    // even when an unrelated portion is already unsupported.
    pub(super) fn preserves(old: Vec<Self>, new: Vec<Self>) -> bool {
        let mut after = Self::union(new).into_iter().peekable();
        for need in Self::union(old) {
            while after
                .peek()
                .is_some_and(|s| s.end.compare(need.start).is_le())
            {
                after.next();
            }
            if !after.peek().is_some_and(|s| {
                s.start.compare(need.start).is_le() && s.end.compare(need.end).is_ge()
            }) {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: i64, z: i64, a: i64, b: i64) -> Quad {
        [[x, z], [x + a, z], [x + a, z + b], [x, z + b]]
    }
    #[test]
    fn i9408_contact_is_open_on_every_axis_and_needed_between_samples() {
        let full = rect(-500, 0, 11000, 10000);
        let actual = rect(0, 0, 10000, 10000);
        let travel = [40000, 0];
        let crosses = |tops: &[Quad]| {
            Span::covered(
                tops.iter()
                    .filter_map(|top| Span::contact([&full, &actual], top, travel))
                    .collect(),
            )
        };
        let first = rect(0, 0, 19000, 2000);
        assert!(!crosses(&[first, rect(30000, 0, 20000, 2000)]));
        assert!(!crosses(&[first, rect(29000, 0, 21000, 2000)]));
        assert!(crosses(&[rect(28999, 0, 21001, 2000), first]));
        assert!(!crosses(&[rect(0, 10000, 50000, 1000)]));
        assert!(!crosses(&[rect(0, 5000, 50000, 0)]));
        assert!(!crosses(&[rect(0, 0, 40000, 1000)]));
        assert!(crosses(&[rect(0, 0, 40001, 1000)]));
    }

    #[test]
    fn i9408_an_existing_gap_does_not_authorize_losing_either_side() {
        let run = |a, b| Span {
            start: At(a, 10),
            end: At(b, 10),
        };
        let old = || vec![run(-1, 4), run(7, 13)];
        assert!(Span::preserves(old(), vec![run(-2, 5), run(4, 11)]));
        assert!(Span::preserves(old(), vec![run(7, 11), run(-2, 4)]));
        assert!(!Span::preserves(old(), vec![run(0, 13)]));
        assert!(!Span::preserves(old(), vec![run(-1, 10)]));
        assert!(!Span::preserves(old(), vec![run(-1, 1), run(1, 12)]));
        assert!(!Span::preserves(old(), vec![run(7, 11)]));
    }
    #[test]
    fn i9408_turn_rounding_and_unrepresentable_coordinates_do_not_supply_contact() {
        let q = [[0, 1000], [1000, 0], [0, -1000], [-1000, 0]];
        let travels = |x| {
            let top = q.map(|[a, b]| [a + x, b]);
            Span::covered(
                Span::contact([&q, &q], &top, [100, 100])
                    .into_iter()
                    .collect(),
            )
        };
        // The leading edge translates parallel to the support edge.
        assert!(travels(1995));
        assert!(!travels(1996));
        assert!(!travels(2000));
        let bad = [[i64::MIN, i64::MAX], [i64::MAX, i64::MIN], [1, 2], [3, 4]];
        assert!(Span::contact([&bad, &bad], &q, [1, 1]).is_none());
        assert!(Span::contact([&q, &q], &q, [i64::MAX, i64::MAX]).is_none());
    }
}
