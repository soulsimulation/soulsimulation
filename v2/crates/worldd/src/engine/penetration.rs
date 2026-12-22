//! Strict overlap of the convex hulls of the actual rounded box corners.
//! An enclosing plan rectangle can occupy air under a sloping surface.

use replica::pose::Vec3;
use sim::activity::carry::{Quad, overlap};

type Points = [Vec3; 8];
type Axis = [i128; 3];

fn difference(a: Vec3, b: Vec3) -> Axis {
    [
        i128::from(a.x) - i128::from(b.x),
        i128::from(a.y) - i128::from(b.y),
        i128::from(a.z) - i128::from(b.z),
    ]
}

fn normal(a: Axis, b: Axis) -> Option<Axis> {
    let d = |i: usize, j: usize| a[i].checked_mul(b[j])?.checked_sub(a[j].checked_mul(b[i])?);
    Some([d(1, 2)?, d(2, 0)?, d(0, 1)?])
}

fn band(points: &[Axis; 8], axis: Axis) -> Option<(i128, i128)> {
    let (mut lo, mut hi) = (i128::MAX, i128::MIN);
    for point in points {
        let d = point[0]
            .checked_mul(axis[0])?
            .checked_add(point[1].checked_mul(axis[1])?)?
            .checked_add(point[2].checked_mul(axis[2])?)?;
        lo = lo.min(d);
        hi = hi.max(d);
    }
    Some((lo, hi))
}

fn level(points: &Points) -> Option<Quad> {
    (0..8)
        .all(|i| {
            points[i].y == points[i & 2].y
                && points[i].x == points[i & !2].x
                && points[i].z == points[i & !2].z
        })
        .then(|| [0, 1, 5, 4].map(|i| [points[i].x, points[i].z]))
}

/// Contact is permitted. For a tilt, integer rounding can move one
/// vertex off its face. Include every face normal and edge pair of
/// the rounded hulls, at most 2 × 56 + 28 × 28 axes. More axes never
/// separate penetrating convex hulls. Work relative to one corner.
/// At the 1000 km limit a box diameter is under 3.47e12 µm, so even
/// two opposite vertices of overlapping bounds give a projection
/// under 8.4e37. A failed checked operation cannot prove separation.
pub(super) fn intersects(a: &Points, b: &Points) -> Option<bool> {
    for k in 0..3 {
        let span = |p: &Points| {
            p.iter().fold((i64::MAX, i64::MIN), |(lo, hi), v| {
                let x = [v.x, v.y, v.z][k];
                (lo.min(x), hi.max(x))
            })
        };
        let (l, h) = span(a);
        let (m, n) = span(b);
        if h <= m || n <= l {
            return Some(false);
        }
    }
    if let (Some(x), Some(y)) = (level(a), level(b)) {
        return Some(overlap(&x, &y));
    }
    let one = a.map(|v| difference(v, a[0]));
    let two = b.map(|v| difference(v, a[0]));
    let separate = |x: Axis, y: Axis| -> Option<bool> {
        let axis = normal(x, y)?;
        if axis == [0; 3] {
            return Some(false);
        }
        let (l, h) = band(&one, axis)?;
        let (m, n) = band(&two, axis)?;
        Some(h <= m || n <= l)
    };
    for p in [a, b] {
        for (i, &origin) in p.iter().enumerate() {
            for (j, &u) in p.iter().enumerate().skip(i + 1) {
                let x = difference(u, origin);
                for &v in &p[j + 1..] {
                    if separate(x, difference(v, origin))? {
                        return Some(false);
                    }
                }
            }
        }
    }
    for (i, &s) in a.iter().enumerate() {
        for &t in &a[i + 1..] {
            let edge = difference(t, s);
            for (j, &p) in b.iter().enumerate() {
                for &q in &b[j + 1..] {
                    if separate(edge, difference(q, p))? {
                        return Some(false);
                    }
                }
            }
        }
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::{kinds::solid::corners, pose::Quat};

    #[test]
    fn i9386_a_tilted_end_has_air_beneath_it() {
        let [w, _, x, _] = Quat::from_yaw_mdeg(45_000).unwrap().parts();
        let turn = Quat::new(w, x, 0, 0).unwrap();
        let base = Vec3::new(0, 2_000_000, 0);
        let beam = corners(
            Vec3::new(0, 51_000, 0),
            Vec3::new(25_000, 51_000, 1_371_000),
            base,
            turn,
        )
        .unwrap();
        let low = beam[4];
        let high = beam[0];
        assert!(low.y < high.y);
        for (z, dy, hit) in [
            (low.z, -1, false),
            (low.z, 0, false),
            (low.z, 1, true),
            (high.z, 1, false),
        ] {
            let post = corners(
                Vec3::ZERO,
                Vec3::new(50_000, 500_000, 50_000),
                Vec3::new(0, low.y + dy - 500_000, z),
                Quat::IDENTITY,
            )
            .unwrap();
            assert_eq!(intersects(&beam, &post), Some(hit));
            assert_eq!(intersects(&post, &beam), Some(hit));
        }
    }

    #[test]
    fn i9386_tilted_world_limits_and_an_odd_edge() {
        let max = 1_000_000_000_000;
        let turn = Quat::new(929_887_697, 309_962_566, 309_962_566, 309_962_566).unwrap();
        let block = corners(
            Vec3::ZERO,
            Vec3::new(max, max, max),
            Vec3::new(max, max, max),
            turn,
        )
        .unwrap();
        assert_eq!(intersects(&block, &block), Some(true));
        let beam = corners(
            Vec3::ZERO,
            Vec3::new(25_500, 51_000, 1_371_500),
            Vec3::ZERO,
            Quat::IDENTITY,
        )
        .unwrap();
        for (z, hit) in [(1_421_250, true), (1_421_500, false), (1_421_501, false)] {
            let post = corners(
                Vec3::ZERO,
                Vec3::new(50_000, 50_000, 50_000),
                Vec3::new(0, 0, z),
                Quat::IDENTITY,
            )
            .unwrap();
            assert_eq!(intersects(&beam, &post), Some(hit));
        }
        assert_eq!(normal([i128::MAX; 3], [i128::MAX; 3]), None);
    }

#[test]
fn i9386_cost() {
    use std::hint::black_box;
    let turn=Quat::new(929_887_697, 309_962_566, 309_962_566, 309_962_566).unwrap();
    let a=corners(Vec3::new(0,51000,0),Vec3::new(25500,51000,1371500),Vec3::ZERO,turn).unwrap();
    let b=corners(Vec3::ZERO,Vec3::new(50000,50000,50000),Vec3::ZERO,Quat::IDENTITY).unwrap();
    let bench=|what:&str,p:&Points,q:&Points| {
        let hit=intersects(p,q).unwrap();
        let mut times=Vec::new();
        for _ in 0..1000{
            let start=std::time::Instant::now();
            let got=intersects(black_box(p),black_box(q));
            times.push(start.elapsed().as_nanos());
            assert_eq!(got,Some(hit));
        }
        times.sort();
        println!("COST-NANO {what} hit={hit} p50={} p95={} max={}",times[500],times[950],times[999]);
    };
    bench("full",&a,&a);
    bench("level",&b,&b);
    let [w,_,x,_]=Quat::from_yaw_mdeg(45000).unwrap().parts();
    let beam=corners(Vec3::ZERO,Vec3::new(25000,51000,1371000),Vec3::ZERO,Quat::new(w,x,0,0).unwrap()).unwrap();
    for (name,d) in [("gap",1),("touch",0),("intersect",-1)]{
        let [lo,hi]=[beam[0],beam[4]];
        let z=(lo.z+hi.z)/2;
        let mut y=-500_000;
        while !intersects(&beam,&b.map(|p|Vec3::new(p.x,p.y+y,z))).unwrap(){y+=1000;}
        while intersects(&beam,&b.map(|p|Vec3::new(p.x,p.y+y,z))).unwrap(){y-=1;}
        let post=b.map(|p|Vec3::new(p.x,p.y+y-d,z));
        bench(name,&beam,&post);
        bench(&format!("{name}-other-first"),&post,&beam);
    }
}
}
