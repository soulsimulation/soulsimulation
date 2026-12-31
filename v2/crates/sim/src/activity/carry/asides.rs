//! The small steps aside a carry may take to bring its load past what stands beside its way.

use super::*;

impl Carry {
    /// The nearest place beside where breaking the carry off now would rest its load ([`Carry::release_landing`]) where
    /// it may rest (#7270; `rests`, given its outline there and the heights it spans resting there, judges the bodies
    /// about it, its carriers too, as its landing will for burying and contact), reached straight across at the height
    /// it is held, each 100 mm of the way meeting no body (`bodies`, those standing inside an outline) but those
    /// already under it and no fixed box of `fixed` at that height ([`Fixed::hit_but`], as a carry is judged, 0.135
    /// C7; a box lower than that is one it then comes down onto, as any release does): searched outward from there in
    /// rings 100 mm apart, sixteen ways round each, out to the load's own length, the offset on the plan, µm. None
    /// when no such place is that near, or the landing has no outline.
    ///
    /// Not judged here: whether its landing would cut a body off (`edit.would-cut-off`), which only the landing's own
    /// guard judges, off the clock (#7353): the caller asks it of each place in turn ([`Carry::clear_asides`]) before
    /// the load goes down, and the load is held meanwhile.
    pub fn clear_aside(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
    ) -> R<Option<Xz>> {
        Ok(self
            .clear_asides(here, fixed, bodies, rests, 1)?
            .first()
            .copied())
    }

    /// The first `most` places beside of [`Carry::clear_aside`], nearest first (#7353: each judged in turn by its
    /// landing's own guard, off the clock, before the load goes down).
    pub fn clear_asides(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
        most: usize,
    ) -> R<Vec<Xz>> {
        self.accepted_asides(here, fixed, bodies, |_, q, band| rests(q, band), most)
    }

    /// The places between those of [`Carry::clear_asides`] (#9719), by its rules, each a whole number of rings from
    /// `shift` along both axes ([`shift_of`]).
    pub fn asides_between(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
        most: usize,
        shift: Xz,
    ) -> R<Vec<Xz>> {
        let far = 2 * self.load.half.x.max(self.load.half.z).max(self.load.half.y);
        let rests = |_, q: &Quad, band| rests(q, band);
        let among = (far, Some(shift), None);
        self.search_asides(here, fixed, bodies, rests, most, among, None)
    }

    /// As [`Carry::clear_asides`], allowing a caller to check a
    /// candidate's actual transfer before looking for the next one.
    pub fn accepted_asides(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
    ) -> R<Vec<Xz>> {
        self.asides_within(
            here,
            fixed,
            bodies,
            rests,
            most,
            2 * self.load.half.x.max(self.load.half.z).max(self.load.half.y),
        )
    }

    /// The same checked sweep, limited to the nearest ring for a crew still
    /// in place with its hands on the load.
    pub fn near_asides(
        &self,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
        most: usize,
    ) -> R<Vec<Xz>> {
        self.asides_within(
            None,
            fixed,
            bodies,
            |_, q, band| rests(q, band),
            most,
            100_000,
        )
    }

    fn asides_within(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        far: i64,
    ) -> R<Vec<Xz>> {
        self.search_asides(here, fixed, bodies, rests, most, (far, None, None), None)
    }

    /// As [`Carry::accepted_asides`], out to `far` and among those places alone that `wanted` takes by where they are:
    /// that is asked first, before anything of the way there is worked out (#9142).
    #[allow(clippy::too_many_arguments)]
    pub fn asides_where(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        far: i64,
        wanted: &dyn Fn(Xz) -> bool,
    ) -> R<Vec<Xz>> {
        let among = (far, None, Some(wanted));
        self.search_asides(here, fixed, bodies, rests, most, among, None)
    }

    /// Same plan, with an active holder. Reject impossible offsets before testing
    /// their geometry, and allow a single corner when a person bars the direct slide.
    /// With `shift`, the places between those instead ([`Carry::asides_between`]).
    #[allow(clippy::too_many_arguments)]
    pub fn around_body<'a>(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        reaches: &'a dyn Fn(Xz) -> bool,
        corner: &'a mut Corner<'a>,
        shift: Option<Xz>,
    ) -> R<Vec<Xz>> {
        let far = 2 * self.load.half.x.max(self.load.half.z).max(self.load.half.y);
        self.search_asides(
            here,
            fixed,
            bodies,
            rests,
            most,
            (far, shift, None),
            Some(Detour { reaches, corner }),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn search_asides(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        mut rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        (far, shift, wanted): Among<'_>,
        mut detour: Option<Detour<'_>>,
    ) -> R<Vec<Xz>> {
        let (Some(landing), Some((under, turn))) = (
            self.release_landing(here.map(|h| h.0))?,
            self.release_under(here),
        ) else {
            return Ok(Vec::new());
        };
        // #8766: its ground's boxes as they stand over its carriers' floor, as its landing reads them.
        let fixed = fixed.seen_from(under.y);
        let fixed = &*fixed;
        let load = self.releasing(here, under.y);
        let material = resting_outline(&load, (under, turn))?;
        // The heights it spans resting `d` aside, as [`Carry::lower_from`] sets it there: from its carriers' floor, or
        // the top of a low box of `fixed` under it ([`rest_top`]), up its upright side. As [`Carry::rests_on`] on its
        // ground: `fixed` is that ground's, and a held load is carried, never among its boxes, so none are its own.
        let resting = |d: Xz| -> R<[i64; 2]> {
            let c = Vec3::new(under.x + d[0], under.y, under.z + d[1]);
            let low = under.y + top_below(fixed, &load, (c, turn), &[], true)?;
            Ok([low, low + 2 * self.load.rest])
        };
        // Sixteen ways round, ppm of a unit step (cos, sin of k * 22.5 degrees).
        const ROUND: [[i64; 2]; 16] = [
            [1_000_000, 0],
            [923_880, 382_683],
            [707_107, 707_107],
            [382_683, 923_880],
            [0, 1_000_000],
            [-382_683, 923_880],
            [-707_107, 707_107],
            [-923_880, 382_683],
            [-1_000_000, 0],
            [-923_880, -382_683],
            [-707_107, -707_107],
            [-382_683, -923_880],
            [0, -1_000_000],
            [382_683, -923_880],
            [707_107, -707_107],
            [923_880, -382_683],
        ];
        let mut found = Vec::new();
        let shifted = |d: [i64; 2]| landing.map(|p| [p[0] + d[0], p[1] + d[1]]);
        let (_, band) = load.as_held()?;
        let first = bodies(&landing);
        let clear = fixed.slide_clear(material, band);

        let free = |q: &Quad| clear(q) && bodies(q).is_subset(&first);
        // A grip that starts and finishes inside the reach circle can translate
        // by at most its diameter. Only unused rings can fund the half-angles.
        let primary = if detour.is_some() {
            far.min(2 * GRIP_REACH)
        } else {
            far
        };
        let mut secondary = Vec::new();
        let guided = detour.is_some();
        let way = |r: i64, [cx, sz]: [i64; 2]| {
            guided
                || (1..=(r + RING - 1) / RING).all(|k| {
                    let s = r.min(RING * k);
                    free(&shifted([s * cx / 1_000_000, s * sz / 1_000_000]))
                })
        };
        const HALF: [[i64; 2]; 16] = [
            [980785, 195090],
            [831470, 555570],
            [555570, 831470],
            [195090, 980785],
            [-195090, 980785],
            [-555570, 831470],
            [-831470, 555570],
            [-980785, 195090],
            [-980785, -195090],
            [-831470, -555570],
            [-555570, -831470],
            [-195090, -980785],
            [195090, -980785],
            [555570, -831470],
            [831470, -555570],
            [980785, -195090],
        ];
        // Each place as its distance and the direction it lies in, ppm of a unit step.
        let rings = |n: i64, round: [[i64; 2]; 16]| -> Vec<(i64, [i64; 2])> {
            let ring = |k: i64| round.map(|way| (RING * k, way));
            (1..=n.min(primary / RING)).flat_map(ring).collect()
        };
        let looks = match shift {
            None => [
                rings(far / RING, ROUND),
                rings(far / RING - primary / RING, HALF),
            ],
            Some(by) => [places_between(by, primary), Vec::new()],
        };
        for look in looks {
            for (r, toward) in look {
                let d = toward.map(|v| r * v / 1_000_000);
                if wanted.is_some_and(|wanted| !wanted(d)) {
                    continue;
                }
                if let Some(extra) = detour.as_ref()
                    && !(extra.reaches)(d)
                {
                    continue;
                }
                // Between the rings the place itself is asked first: most fall there, and it costs less.
                if shift.is_none() && !way(r, toward) {
                    continue;
                }
                let target = shifted(d);
                let below = resting(d)?;
                let top = below[0] - under.y;
                let contact = material.map(|p| [p[0] + d[0], p[1] + d[1]]);
                if !borne_at_top(fixed, top, contact)
                    || !self.box_borne(
                        fixed,
                        top,
                        (Vec3::new(under.x + d[0], under.y, under.z + d[1]), turn),
                    )
                    || fixed.hit_but(&target, [top, band[1]], &[]).is_some()
                    || (shift.is_some() && !way(r, toward))
                {
                    continue;
                }
                if let Some(extra) = detour.as_mut() {
                    if !rests(d, &target, below) {
                        continue;
                    }
                    let sweep = |a: Xz, b: Xz| -> Result<(), Option<Id>> {
                        let q = shifted(a);
                        let end = shifted(b);
                        let dir = [b[0] - a[0], b[1] - a[1]];
                        // A person already below can stay beneath a high leg.
                        // After separation no later leg can cross that person.
                        let allowed = bodies(&q);
                        if !allowed.is_subset(&first) {
                            return Err(None);
                        }
                        let hit = |o: &Quad| {
                            if !clear(o) {
                                return Err(None);
                            }
                            if let Some(id) = bodies(o).difference(&allowed).next() {
                                return Err(Some(*id));
                            }
                            Ok(())
                        };
                        let n = (leg_distance(dir[0], dir[1]) + RING - 1) / RING;
                        if n == 0 || n > (far + RING - 1) / RING {
                            return Err(None);
                        }
                        for k in 1..=n {
                            let p = shifted([a[0] + k * dir[0] / n, a[1] + k * dir[1] / n]);
                            hit(&p)?;
                        }
                        for i in 0..4 {
                            let j = (i + 1) % 4;
                            if i128::from(q[j][0] - q[i][0]) * i128::from(dir[1])
                                != i128::from(q[j][1] - q[i][1]) * i128::from(dir[0])
                            {
                                hit(&[q[i], q[j], end[j], end[i]])?;
                            }
                        }
                        Ok(())
                    };
                    match sweep([0, 0], d) {
                        Ok(()) => found.push(d),
                        Err(None) => continue,
                        Err(Some(id)) => {
                            if secondary.len() < most
                                && let Some(m) = (extra.corner)(d, id, &landing, below)
                                && sweep([0, 0], m).is_ok()
                                && sweep(m, d).is_ok()
                            {
                                secondary.push(d);
                            }
                        }
                    }
                } else {
                    // The track goes across at the held height before lowering.
                    // The four strips swept by the edges close gaps between probes.
                    let clear = (0..4).all(|i| {
                        let j = (i + 1) % 4;
                        let strip = [landing[i], landing[j], target[j], target[i]];
                        let edge = [landing[j][0] - landing[i][0], landing[j][1] - landing[i][1]];
                        i128::from(edge[0]) * i128::from(d[1])
                            == i128::from(edge[1]) * i128::from(d[0])
                            || free(&strip)
                    });
                    if clear && rests(d, &target, below) {
                        found.push(d);
                    }
                }
                if found.len() >= most {
                    return Ok(found);
                }
            }
            if !found.is_empty() || !secondary.is_empty() {
                break;
            }
        }
        found.extend(secondary.into_iter().take(most.saturating_sub(found.len())));
        Ok(found)
    }
}
