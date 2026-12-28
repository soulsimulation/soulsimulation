//! #11082: over a step beside somebody who stays where they stand. A step from one thing's floor onto another's (two
//! sheets of a deck side by side) is as wide as the two floors meet, and its crossing is one track over the middle of
//! that. One who stays there by its own order ([`Runner::staying`](crate::host::Runner)) is moved for nobody, so they
//! would shut the step for as long as they stay. A crossing goes over it beside them instead: along the line nearest the
//! middle that keeps [`LANDING_ROOM`] from everybody who stays. With nobody who stays by the middle, or with no such line,
//! the step is crossed as ever.
use super::*;
use crate::host::Planned;

/// How far apart the lines tried over a step are, µm.
const NEXT: i64 = 25_000;

/// Somebody at rest on a floor of a thing: which floor, where in its frame, and whether they stay there by their own order.
#[derive(Clone, Copy, Debug)]
pub struct Bystander {
    pub who: Id,
    pub on: Id,
    pub at: Vec3,
    pub stays: bool,
}

/// `p` moved on by `by` of `along`, which is `long` long: over the ground, µm.
fn moved(p: Vec3, along: Vec3, by: i64, long: i64) -> Vec3 {
    Vec3::new(p.x + along.x * by / long, p.y, p.z + along.z * by / long)
}

/// A step as it may be crossed, in one frame: its line over the middle, the way along its ends, how long that is, and how
/// far from the middle it may be crossed to either side.
struct Over {
    line: [Vec3; 2],
    along: Vec3,
    long: i64,
    most: i64,
}

impl Over {
    fn at(&self, by: i64) -> [Vec3; 2] {
        self.line.map(|p| moved(p, self.along, by, self.long))
    }

    /// How far along its ends the step is crossed past `stays`: 0 is its middle, and `None` that it is crossed there. One
    /// who sets out `from` a point crosses as near to it as may be, and is not carried through anybody on the way there.
    /// It lands clear of `others` where that may be. `holds`: whether both ends of a line may be stood on.
    fn past(
        &self,
        from: Option<Vec3>,
        stays: &[Vec3],
        others: &[Vec3],
        holds: impl Fn(i64) -> bool,
    ) -> Option<i64> {
        let clear = |[a, b]: [Vec3; 2], of: &[Vec3]| {
            of.iter().all(|p| to_segment(*p, a, b) >= LANDING_ROOM)
        };
        if clear(self.line, stays) {
            return None;
        }
        let [a, _] = self.line;
        let own = from.map_or(0, |p| {
            let of = |d: i64, l: i64| i128::from(d) * i128::from(l);
            let on = of(p.x - a.x, self.along.x) + of(p.z - a.z, self.along.z);
            (on / i128::from(self.long)) as i64
        });
        (0..=self.most / NEXT)
            .flat_map(|k| [k * NEXT, -k * NEXT])
            .filter(|by| clear(self.at(*by), stays) && holds(*by))
            .min_by_key(|by| {
                let [a, b] = self.at(*by);
                let through = from.is_some_and(|p| !clear([p, a], stays));
                (through, !clear([b, b], others), (by - own).abs())
            })
    }
}

impl Town {
    /// How far beside its middle `body` crosses `l` from its end `near`, in the frame of the floor it stands on and in the
    /// one it goes to: `None` over the middle, as every link that is no step between two things' floors is crossed.
    pub(super) fn past(
        &self,
        l: &crate::links::Link,
        near: usize,
        body: &Body,
        from: Option<Vec3>,
    ) -> Option<[Vec3; 2]> {
        let me = body.id;
        if l.kind != Kind::Step || !self.stood.iter().any(|s| s.stays && s.who != me) {
            return None;
        }
        let (a, b) = (l.ends[near]?, l.ends[1 - near]?);
        let own = self.buildings.iter().find(|x| x.link(l.id).is_some())?;
        if own.floors.contains_key(&a.floor) && own.floors.contains_key(&b.floor) {
            return None;
        }
        let (here, there) = (self.frame_of(a.floor)?, self.frame_of(b.floor)?);
        let into = |p: Vec3| back(&here, there.point(p).ok()?).ok();
        let on = |stays: bool| -> Vec<Vec3> {
            let of = self
                .stood
                .iter()
                .filter(|s| s.stays == stays && s.who != me);
            of.filter_map(|s| match s.on {
                on if on == a.floor => Some(s.at),
                on if on == b.floor => into(s.at),
                _ => None,
            })
            .collect()
        };
        let along = |e: &End| Vec3::new(e.b.x - e.a.x, 0, e.b.z - e.a.z);
        let (long, wide) = (flat(a.a, a.b), flat(b.a, b.b));
        if long == 0 || wide == 0 {
            return None;
        }
        let over = Over {
            line: [a.middle(), into(b.middle())?],
            along: along(&a),
            long,
            most: long.min(wide) / 2,
        };
        let by = |k: i64| {
            [
                moved(Vec3::ZERO, along(&a), k, long),
                moved(Vec3::ZERO, along(&b), k, wide),
            ]
        };
        let holds = |k: i64| {
            let [p, q] = by(k);
            let stands = |e: &End, d: Vec3| {
                let m = e.middle();
                let at = Vec3::new(m.x + d.x, m.y, m.z + d.z);
                // Where it is asked, not at the nearest edge: that may be beside whoever stays.
                self.landing(body, e.floor, at)
                    .is_some_and(|q| flat(q, at) <= NEXT)
            };
            stands(&a, p) && stands(&b, q)
        };
        over.past(from, &on(true), &on(false), holds).map(by)
    }

    /// `legs` of a walk of `body`, each to cross a step beside whoever stays on its middle ([`Town::past`]).
    pub(super) fn legs_past(&self, body: &Body, legs: &mut [Leg]) {
        if self.stood.is_empty() {
            return;
        }
        let Ok((_, _, buildings, link_at)) = self.geometry(self.size_of(body.id)) else {
            return;
        };
        let mut on = node_of(body);
        for leg in legs {
            let Some(l) = leg.link.and_then(|id| find_link(link_at, buildings, id)) else {
                continue;
            };
            let near = (0..2)
                .filter(|&k| l.ends[k].is_some_and(|e| e.floor == on))
                .min_by_key(|&k| l.ends[k].map_or(i128::MAX, |e| dist2(leg.to, e.middle())));
            let Some((near, far)) = near.and_then(|k| Some((k, l.ends[1 - k]?))) else {
                return;
            };
            if let Some([by, _]) = self.past(l, near, body, None) {
                leg.to = Vec3::new(leg.to.x + by.x, leg.to.y, leg.to.z + by.z);
            }
            on = far.floor;
        }
    }

    /// The planner's answers, as its map gives them, for the walks of a world where somebody stays on a step: it knows of
    /// no such order.
    pub fn answers_past(&self, c: &Controller, planned: &mut Planned) {
        if self.stood.is_empty() {
            return;
        }
        for (who, (_, placed)) in &mut planned.places {
            if let (Some(body), Ok((_, legs, _))) = (c.body(*who), placed) {
                self.legs_past(body, legs);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet's end that meets the next one, 1.2 m wide, and the landing on that, as the two-floor row has them.
    fn step() -> Over {
        let at = |z: i64| Vec3::new(0, 0, z * 1000);
        Over {
            line: [at(-269), at(-949)],
            along: Vec3::new(1_146_000, 0, 0),
            long: 1_146_000,
            most: 573_000,
        }
    }

    fn mm(x: i64, z: i64) -> Vec3 {
        Vec3::new(x * 1000, 0, z * 1000)
    }

    #[test]
    fn i11082_a_step_is_crossed_over_its_middle_unless_somebody_stays_there() {
        let any = |_: i64| true;
        assert_eq!(step().past(None, &[], &[], any), None);
        assert_eq!(step().past(None, &[mm(320, -693)], &[], any), None);
        assert_eq!(step().past(None, &[], &[mm(0, -949)], any), None);
    }

    #[test]
    fn i11082_a_step_is_crossed_beside_one_who_stays_on_its_middle() {
        let (any, stays) = (|_: i64| true, [mm(11, -693)]);
        assert_eq!(step().past(None, &stays, &[], any), Some(-325_000));
        // As near as may be to where a walker sets out from, and past whoever else stands where it would land.
        let from = Some(mm(400, -200));
        assert_eq!(step().past(from, &stays, &[], any), Some(400_000));
        let other = [mm(-300, -949)];
        assert_eq!(step().past(None, &stays, &other, any), Some(350_000));
        // One side has no floor any more.
        assert_eq!(step().past(None, &stays, &[], |by| by > 0), Some(350_000));
    }

    #[test]
    fn i11082_a_step_that_those_who_stay_shut_on_both_sides_is_crossed_as_ever() {
        let stays = [mm(-300, -693), mm(300, -693)];
        assert_eq!(step().past(None, &stays, &[], |_| true), None);
    }
}
