//! The way a body climbs to a place above the ground, and down from it.

use super::*;

/// How far apart `a` and `b` are across the floor, as the nearest free place to a body is chosen: the larger of the x
/// and z gaps, µm.
pub(super) fn far_between(a: Vec3, b: Vec3) -> i64 {
    a.minus(b).map_or(i64::MAX, |d| d.x.abs().max(d.z.abs()))
}

/// How far apart `a` and `b` are across the floor in a straight line, µm, as a glide between them is timed
/// ([`step_off_time`]): on a diagonal the larger axis gap is as little as 1/√2 of it, and a glide timed by that peaked
/// at 1.4 times a walk (#9035).
pub(super) fn plan_between(a: Vec3, b: Vec3) -> i64 {
    a.minus(b).map_or(i64::MAX, |d| {
        let (x, z) = (i128::from(d.x), i128::from(d.z));
        i64::try_from((x * x + z * z).isqrt()).unwrap_or(i64::MAX)
    })
}

/// The stand point of place `k` of seat `at` (#5883): the seat's stand point moved by the place's offset, turned as
/// the seat faces, at the stand point's height.
pub(super) fn spot_stand(at: &PlaceAt, k: u32) -> Option<Vec3> {
    let (stand, d) = (at.stand().ok()?, at.facing.rotate(at.spot(k)).ok()?);
    Some(Vec3::new(stand.x + d.x, stand.y, stand.z + d.z))
}

/// How far from a seat's stand point a rising body may stand, µm: its own clearance radius for its admitted class.
pub fn rise_bound(build: Build) -> i64 {
    build.size.radius_mm() * 1000
}

/// How far from its seat's point a body that cannot rise at the stand point climbs out, µm (E11d): a step off a boat
/// onto the bank, never a walk.
pub const CLIMB_BOUND: i64 = 3_000_000;

/// The grid, µm, on which the nearest floor within [`CLIMB_BOUND`] is searched.
pub const CLIMB_STEP: i64 = 100_000;

/// How often, µm, a climb out's line is sampled for the floor (a cut for a wall or a box is at least two body radii wide).
pub const CLIMB_SAMPLE: i64 = 50_000;

/// What a climb out is named in [`Slots::climbs`].
pub const CLIMB_OUT: &str = "climb-out";

/// A body that rose where its stand point and the short search beside it were off the floor (E11d), carried from its
/// seat's point to `to` on the floor at walking speed ([`crate::gaits::WALK`]), in a straight line, from `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClimbOut {
    pub body: Id,
    pub thing: Id,
    pub from: Vec3,
    pub to: Vec3,
    pub at: Micros,
}

/// A thing's own boxes on its floor (`crate::ground::scene::Solid`'s rings, µm, x and z in the floor's frame): what a
/// body climbing out of one of its seats may pass over ([`Slots::footprint`]).
pub type Footprint = Vec<[[i64; 2]; 4]>;

/// Whether `p` lies within `grow` of the convex ring `r` (x and z, µm): inside it, or that near one of its edges.
pub(super) fn near_ring(r: &[[i64; 2]; 4], p: [i64; 2], grow: i64) -> bool {
    let o = |a: [i64; 2], b: [i64; 2]| {
        i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
            - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0])
    };
    let sides: Vec<i128> = (0..4).map(|k| o(r[k], r[(k + 1) % 4])).collect();
    if sides.iter().all(|&s| s >= 0) || sides.iter().all(|&s| s <= 0) {
        return true;
    }
    let g = i128::from(grow);
    (0..4).any(|k| {
        let (a, b) = (r[k], r[(k + 1) % 4]);
        let (dx, dz) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
        let (px, pz) = (i128::from(p[0] - a[0]), i128::from(p[1] - a[1]));
        let l2 = dx * dx + dz * dz;
        let t = if l2 == 0 {
            0
        } else {
            ((px * dx + pz * dz) * 1_000_000 / l2).clamp(0, 1_000_000)
        };
        let (cx, cz) = (dx * t / 1_000_000 - px, dz * t / 1_000_000 - pz);
        cx * cx + cz * cz <= g * g
    })
}

/// The points a climb out looks at, as squared distance, x and z from the seat's point: the grid of [`CLIMB_STEP`] within
/// [`CLIMB_BOUND`], nearest first (ties by x, then z). Sorted once.
fn climb_grid() -> &'static [(i64, i64, i64)] {
    static GRID: std::sync::OnceLock<Vec<(i64, i64, i64)>> = std::sync::OnceLock::new();
    GRID.get_or_init(|| {
        let n = CLIMB_BOUND / CLIMB_STEP;
        let mut grid: Vec<(i64, i64, i64)> = (-n..=n)
            .flat_map(|i| (-n..=n).map(move |j| (i * CLIMB_STEP, j * CLIMB_STEP)))
            .map(|(dx, dz)| (dx * dx + dz * dz, dx, dz))
            .filter(|(d2, ..)| *d2 <= CLIMB_BOUND * CLIMB_BOUND)
            .collect();
        grid.sort_unstable();
        grid
    })
}

/// What a climb out (E11d) is checked against: the floor and the water on it ([`Footing`]), the boxes of the thing
/// climbed out of, and whether a body already stands at a point; from where (`from`, x and z) and the height of
/// the floor it starts from (`base`).
pub(super) struct Climb<'a> {
    pub(super) ground: &'a dyn Footing,
    pub(super) own: &'a [[[i64; 2]; 4]],
    pub(super) taken: &'a dyn Fn(Vec3) -> bool,
    pub(super) from: Vec3,
    pub(super) base: i64,
    pub(super) build: Build,
}

impl<'a> Climb<'a> {
    /// From the point of seat `at`, whose thing's own boxes are `own`.
    pub(super) fn of(
        ground: &'a dyn Footing,
        at: &PlaceAt,
        own: &'a [[[i64; 2]; 4]],
        taken: &'a dyn Fn(Vec3) -> bool,
        build: Build,
    ) -> Climb<'a> {
        Climb {
            ground,
            own,
            taken,
            from: Vec3::new(at.point.x, 0, at.point.z),
            base: at.point.y - at.place.height,
            build,
        }
    }

    /// Where the body stands at `p` on the floor, when it may land there: a dry floor point within a step's height
    /// ([`crate::ground::STEP`]) of the floor it starts from, where no body stands.
    pub(super) fn landing(&self, p: Vec3) -> Option<Vec3> {
        let at = self.ground.stand(p)?;
        let foot = at.y - self.build.hover_mm * 1000;
        ((foot - self.base).abs() <= crate::ground::STEP * 1000 && !(self.taken)(at)).then_some(at)
    }

    /// Whether landing at `l` leaves the body on the main ground: not in ground sealed off from it for its size
    /// ([`Floors::sealed`]), where it would be shut in.
    pub(super) fn open(&self, l: Vec3) -> bool {
        !self.ground.sealed(l)
    }

    /// Whether the straight line from `from` to `to` is a way out, sampled every [`CLIMB_SAMPLE`]: each point off the
    /// floor lies over water or wading ground, or on the boxes of the thing climbed out of (grown by the body's
    /// clearance), never on another cut (a wall, a fence, a box, another hull); and once on the floor it stays on it.
    pub(super) fn way_out(&self, to: Vec3) -> bool {
        self.way(to, 0)
    }

    /// [`Climb::way_out`] for a sit, whose body stands at `to` already, and for a rise to the seat's own exit: between
    /// the water and the floor there may lie a strip that is neither, narrower than the body's clearance: a bank too
    /// steep to stand on, which it steps over (#11181). A cut is never that narrow, since each takes the clearance from
    /// floor and water on both its sides.
    pub(super) fn way_in(&self, to: Vec3) -> bool {
        let clearance = (self.build.size.radius_mm() + crate::ground::MARGIN) * 1000;
        self.way(to, clearance / CLIMB_SAMPLE)
    }

    /// [`Climb::way_out`], with at most `steep` samples between the water and the floor that are neither.
    pub(super) fn way(&self, to: Vec3, steep: i64) -> bool {
        let from = self.from;
        let grow = (self.build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let len = (dx * dx + dz * dz).isqrt() as i64;
        let n = len / CLIMB_SAMPLE + 1;
        let (mut on, mut over, mut bank) = (false, false, 0);
        for k in 0..=n {
            let p = Vec3::new(
                from.x + (dx * i128::from(k) / i128::from(n)) as i64,
                0,
                from.z + (dz * i128::from(k) / i128::from(n)) as i64,
            );
            let here = self.ground.holds(p);
            if on && !here {
                return false;
            }
            if !here && !self.passes(p, grow) {
                bank += 1;
                if !over || bank > steep {
                    return false;
                }
            } else if bank > 0 && self.ground.wet(p) {
                return false;
            }
            over |= !here && self.ground.wet(p);
            on |= here;
        }
        on
    }

    /// Whether a way may lead over `p`, a point off the floor: over water or wading ground, or on the boxes of the thing
    /// climbed out of, grown by `grow`; or on the line where the floor begins. The water is asked by the whole
    /// millimetre and the floor by the micrometre, so up to half a millimetre before a quay's edge a point is neither:
    /// there the floor is asked by the same whole millimetre (#11181: a sample there left no way into a boat).
    fn passes(&self, p: Vec3, grow: i64) -> bool {
        let whole = |um: i64| (um + 500 * um.signum()) / 1000 * 1000;
        self.ground.wet(p)
            || self.own.iter().any(|r| near_ring(r, [p.x, p.z], grow))
            || self.ground.holds(Vec3::new(whole(p.x), p.y, whole(p.z)))
    }

    /// Whether the straight line from `from` to `to`, sampled as [`Climb::way_out`] samples it, is a step that passes
    /// nothing (#8853): each sample is on the floor, or lies on the boxes of the thing stepped off (grown by the body's
    /// clearance) within `own`, the stretch of that cut the place lies in ([`OwnCut`]); once on the floor it stays on
    /// it; and no sample is `near` a body. Never over water, so every such line is a way out too.
    pub(super) fn way_clear(&self, to: Vec3, own: &OwnCut, near: &dyn Fn(Vec3) -> bool) -> bool {
        let from = self.from;
        let grow = (self.build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let n = (dx * dx + dz * dz).isqrt() as i64 / CLIMB_SAMPLE + 1;
        let most2 = i128::from(own.most) * i128::from(own.most);
        let mut on = false;
        for k in 0..=n {
            let (sx, sz) = (
                dx * i128::from(k) / i128::from(n),
                dz * i128::from(k) / i128::from(n),
            );
            let p = Vec3::new(from.x + sx as i64, 0, from.z + sz as i64);
            let here = self.ground.holds(p);
            if !here {
                let along = sx * i128::from(own.out[0]) + sz * i128::from(own.out[1]);
                if on
                    || along < 0
                    || along > own.end
                    || sx * sx + sz * sz > most2
                    || !self.own.iter().any(|r| near_ring(r, [p.x, p.z], grow))
                {
                    return false;
                }
            }
            if near(p) {
                return false;
            }
            on |= here;
        }
        on
    }

    /// Whether the straight line from `from` to `to`, sampled as [`Climb::way_out`] samples it, passes only over open
    /// floor, water or wading ground, or the boxes of the thing it is in (grown by the body's clearance): never through
    /// another cut (a wall, a box, another hull). A move over between two places of one thing (#7265) takes it.
    pub(super) fn way_over(&self, to: Vec3) -> bool {
        let from = self.from;
        let grow = (self.build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let n = (dx * dx + dz * dz).isqrt() as i64 / CLIMB_SAMPLE + 1;
        (0..=n).all(|k| {
            let p = Vec3::new(
                from.x + (dx * i128::from(k) / i128::from(n)) as i64,
                0,
                from.z + (dz * i128::from(k) / i128::from(n)) as i64,
            );
            self.ground.holds(p) || self.passes(p, grow)
        })
    }

    /// Where the straight line from `from` to `to` first stands on the floor, sampled as [`Climb::way_out`] samples it
    /// (x and z; `to` when no sample does). Before it the line is over water or the thing's own boxes (#5669: a body
    /// stepping off a raised slot keeps its height until here, so it never sinks into its thing's own boxes).
    pub(super) fn first_on(&self, to: Vec3) -> Vec3 {
        let from = self.from;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let n = (dx * dx + dz * dz).isqrt() as i64 / CLIMB_SAMPLE + 1;
        (0..=n)
            .map(|k| {
                Vec3::new(
                    from.x + (dx * i128::from(k) / i128::from(n)) as i64,
                    0,
                    from.z + (dz * i128::from(k) / i128::from(n)) as i64,
                )
            })
            .find(|&p| self.ground.holds(p))
            .unwrap_or(to)
    }

    /// How far a floor or a box reaches past the last point the body stands at, µm.
    pub(super) fn clearance(&self) -> i64 {
        (self.build.size.radius_mm() + crate::ground::MARGIN) * 1000
    }

    /// How far from `from` toward `to` the thing's own boxes reach, µm (x and z, sampled as [`Climb::way_out`] samples
    /// it); None when they are nowhere on that line.
    pub(super) fn own_to(&self, to: Vec3) -> Option<i64> {
        let from = self.from;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let len = (dx * dx + dz * dz).isqrt() as i64;
        let n = len / CLIMB_SAMPLE + 1;
        (0..=n)
            .rev()
            .find(|k| {
                let p = [
                    from.x + (dx * i128::from(*k) / i128::from(n)) as i64,
                    from.z + (dz * i128::from(*k) / i128::from(n)) as i64,
                ];
                self.own.iter().any(|r| near_ring(r, p, 0))
            })
            .map(|k| len * k / n)
    }

    /// The open gap between the floor's edge and the thing's own boxes on the line from `from` to `to`, µm (#11181):
    /// nothing there holds a body. None when the line starts on the floor or the thing has no boxes on it.
    pub(super) fn gap(&self, to: Vec3) -> Option<i64> {
        let on = self.first_on(to);
        let far = plan_between(self.from, on);
        let own = self.own_to(on)?;
        (far > 0).then(|| (far - self.clearance() - own).max(0))
    }

    /// Whether `p` is within [`CLIMB_BOUND`] of `from`.
    pub(super) fn near(&self, p: Vec3) -> bool {
        let (dx, dz) = (i128::from(p.x - self.from.x), i128::from(p.z - self.from.z));
        dx * dx + dz * dz <= i128::from(CLIMB_BOUND) * i128::from(CLIMB_BOUND)
    }

    /// The nearest landing within [`CLIMB_BOUND`] of `from` with a way out, on a grid of [`CLIMB_STEP`] (ties by x,
    /// then z), on the main ground: a sealed pocket nearer is passed over for the nearest unsealed landing
    /// ([`Climb::open`]).
    pub(super) fn nearest(&self) -> Option<Vec3> {
        self.nearest_where(&|l| self.open(l))
    }

    /// [`Climb::nearest`] among the landings `ok` keeps.
    pub(super) fn nearest_where(&self, ok: &dyn Fn(Vec3) -> bool) -> Option<Vec3> {
        climb_grid()
            .iter()
            .map(|(_, dx, dz)| Vec3::new(self.from.x + dx, 0, self.from.z + dz))
            .find_map(|p| self.landing(p).filter(|&l| ok(l) && self.way_out(l)))
    }
}

/// Where a body of `build` that cannot rise at its seat `at`'s stand point (nor beside it, [`rise_point`]) climbs out
/// to on `ground` (E11d), with a way out from the seat's point: first the stand points of the thing's other seats
/// (`around`, by slot), each with its own short search; then the nearest point of the floor within [`CLIMB_BOUND`] of
/// the seat's point, on a grid of [`CLIMB_STEP`] (ties by x, then z). A target is a dry floor point within a step's
/// height of the seat's floor where no body stands (`taken`), and the line to it passes only over water, wading
/// ground or the seat's thing's own boxes before it reaches the floor. Never ground sealed off from the main
/// ground ([`Floors::sealed`]) while an unsealed target is within the bound; with none, the nearest sealed one, so the
/// body is never kept in its seat for good (a restart then places it out of the pocket). Bounded and the same for the
/// same inputs. `None`: no such floor within the bound.
pub(super) fn climb_point(
    ground: &dyn Footing,
    at: &PlaceAt,
    around: &Around,
    taken: &dyn Fn(Vec3) -> bool,
    build: Build,
) -> R<Option<Vec3>> {
    let cl = Climb::of(ground, at, &around.own, taken, build);
    let others = around.places.iter();
    for o in others.filter(|o| o.floor == at.floor && o.place.slot != at.place.slot) {
        if let Some((p, _)) = rise_search(o, rise_bound(build), &|q| ground.holds(q))?
            && cl.near(p)
            && let Some(l) = cl.landing(p)
            && cl.open(l)
            && cl.way_out(l)
        {
            return Ok(Some(l));
        }
    }
    Ok(cl.nearest().or_else(|| cl.nearest_where(&|_| true)))
}
