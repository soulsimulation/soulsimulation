//! A thing that is carried: its [`Load`] as its entry states it, how it lies and is held, and the places around it.

use super::*;

/// A load as its kind's entry states it (0.135 C2), µm along and across the carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    /// Half the side it is carried along, lengthways: the one its grips are on ([`Load::of`], #8885).
    pub half_length: i64,
    /// Half its width on the plan while carried: the larger of its other two sides.
    pub half_width: i64,
    /// Its two outermost grips along its length, from its middle: the back's, then the front's.
    pub grips: [i64; 2],
    /// The grips between those, from the back toward the front (0.135 C5): each a side carrier's, beside it. A crew
    /// of six has four sides, so a load with more keeps its first four.
    pub inner: [Option<i64>; INNER],
    /// How many must carry it (`state.carry_crew`'s default, else `state.hold_crew`'s, 0.135 C6; two when it says
    /// neither).
    pub crew: u64,
    /// The turn from its own frame to the carry's (0.135 C4): its longest side along the carry's +x, from the back
    /// carrier to the front; a load whose length lies flat keeps its up, one whose length stands is laid flat.
    pub turn: Quat,
    /// The middle of its bounds in its own frame, µm: held at the carry's slot, set down between its carriers.
    pub middle: Vec3,
    /// Half its side that stands upright once turned, µm: how high its middle rests when it is set down.
    pub rest: i64,
    /// The end of its long axis in its own frame, from its middle, µm (half its length along that axis, +).
    pub long: Vec3,
    /// Half its bounds in its own frame, µm (0.135 C7: what it takes up as it is held, whichever way it is turned).
    pub half: Vec3,
    /// How high above its carriers' feet its carry's node is while it is held, µm (#5067: the carry's own height;
    /// E210, #5462: its grips at [`Load::grip`], [`Load::carried_at`]), or [`STAND_LIFT`] for a load that stands as it is
    /// held ([`Load::held_at`]).
    pub carried: i64,
    /// How far above its carry's node its middle is as it is held, µm: none for a load held by its middle
    /// ([`Load::held`]); a part taken where its origin is ([`Load::held_at`]) has its middle that far above it.
    pub above: i64,
    /// The middle of its two end grips ([`Load::grips`]) from its middle, in its own frame, µm (E210): how far its
    /// grips are above its middle as it is held is this turned as it is held.
    pub grip_mid: Vec3,
    /// Mean hand height of the crew's two ends above their supporting surface, µm.
    pub grip: i64,
}

/// Whether an entry states a load (#7136): it says how many carry it (`state.carry_crew`), or how many hold it
/// (`state.hold_crew`, the crew [`Load::of`] falls back on) and names a grip point, or gives a grip lying hand offsets
/// (`hand_offsets_mm`). Grip points alone do not: a thing held in one hand, a barrow's handles or a chest's drawer
/// pulls are grips and no load; nor does a crew that holds a part with no grip where it is seated. An entry that
/// states no load is left out by [`Load::stated`] when it does not read as one.
pub fn states_load(entry: &Json) -> bool {
    let crew = |field: &str| entry.get("state").and_then(|s| s.get(field)).is_some();
    let points = entry.get("points").and_then(Json::obj).unwrap_or(&[]);
    crew("carry_crew")
        || (crew("hold_crew")
            && points
                .iter()
                .any(|(_, p)| p.get("role").and_then(Json::str) == Some("grip")))
        || points
            .iter()
            .any(|(_, p)| p.get("hand_offsets_mm").is_some())
}

/// Which carrier of a crew: its front, its back, or a side carrier by its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Front,
    Back,
    Side(Id),
}

/// A carrier out of reach of its grip as its crew lifts or takes (#8833): the refusal's name, its words up to its
/// next step, which carrier it is, and where that one stands to reach its grip, on the plan of the ground the crew
/// stands on, µm. The point is a value, so who answers can give it as a fact and no reader takes it out of the words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffGrip {
    pub name: &'static str,
    pub words: String,
    pub who: Holder,
    pub to: Xz,
}

/// Why a check of a crew and its grips refuses ([`Load::lift_grips`], [`Load::side_grips`], a take's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoLift {
    Refused(Refusal),
    OffGrip(OffGrip),
}

impl From<Refusal> for NoLift {
    fn from(r: Refusal) -> NoLift {
        NoLift::Refused(r)
    }
}

impl NoLift {
    /// The refusal in words alone, the point as the open ground's plan gives it: `...; next: stand at (x, z) mm`.
    pub fn said(self) -> Refusal {
        match self {
            NoLift::Refused(r) => r,
            NoLift::OffGrip(o) => Refusal {
                name: o.name,
                detail: format!(
                    "{}; next: {}",
                    o.words,
                    replica::intents::stand_words([o.to[0], 0, o.to[1]], None)
                ),
            },
        }
    }
}

impl Load {
    /// Choose a height on a copy of the kind's load, before checking reach or starting a track.
    /// Walkers of every size keep the same hand height. Stature still limits reach independently.
    pub fn for_ends(mut self, ends: [replica::kinds::sizes::Build; 2]) -> R<Self> {
        let mut sum = 0_i128;
        for end in ends {
            let h = if end.hover_mm == 0 {
                HEIGHT
            } else {
                let mm = end.grip_mm.unwrap_or(end.hover_mm.saturating_sub(300));
                let Some(h) = mm.checked_mul(1000).filter(|h| *h > 0) else {
                    return refuse(
                        "carry-grip-out-of-reach",
                        "a floating grip must be above the floor",
                    );
                };
                h
            };
            sum += i128::from(h);
        }
        self.grip = (sum / 2) as i64;
        self.carried = self.carried_at()?;
        Ok(self)
    }

    /// B9's 2 m board, held at its ends: a load whose kind has no entry.
    pub fn board() -> Load {
        Load {
            half_length: HALF_LENGTH,
            half_width: HALF_WIDTH,
            grips: [-HALF_LENGTH, HALF_LENGTH],
            inner: [None; INNER],
            crew: 2,
            turn: Quat::IDENTITY,
            middle: Vec3::ZERO,
            rest: 0,
            long: Vec3::new(HALF_LENGTH, 0, 0),
            half: Vec3::new(HALF_LENGTH, 0, HALF_WIDTH),
            carried: HEIGHT,
            above: 0,
            grip: HEIGHT,
            grip_mid: Vec3::ZERO,
        }
    }

    /// Its long axis on the plan, lying turned `o` (µm, from its middle to the + end of its length); none when that
    /// axis stands more than half upright (a standing frame: its carriers take it along the line they stand on).
    pub fn lies_along(&self, o: Quat) -> R<Option<Xz>> {
        let v = o.rotate(self.long).map_err(pose_refusal)?;
        Ok((2 * len([v.x, v.z]) >= self.half_length).then_some([v.x, v.z]))
    }

    /// The load lifted the other way round, its + end behind (0.135 C4): its grips swapped, and a half turn more so it
    /// does not swing round as it is lifted.
    pub fn reversed(&self) -> R<Load> {
        let half = Quat::from_yaw_mdeg(180_000).map_err(pose_refusal)?;
        let mut inner = [None; INNER];
        for (k, g) in self.inner.iter().flatten().rev().enumerate() {
            inner[k] = Some(-g);
        }
        Ok(Load {
            grips: [-self.grips[1], -self.grips[0]],
            inner,
            turn: half.then(self.turn).map_err(pose_refusal)?,
            ..*self
        })
    }

    /// Where the load is held in the carry's slot (0.135 C4): its middle at the slot's origin, its long axis between
    /// the carriers. Its position and orientation in the carry's frame.
    pub fn held(&self) -> R<(Vec3, Quat)> {
        let m = self.turn.rotate(self.middle).map_err(pose_refusal)?;
        Ok((Vec3::new(-m.x, -m.y, -m.z), self.turn))
    }

    /// The load held at `position` turned `turn` in its crew's slot instead of as [`Load::held`] has it (a frame taken
    /// standing from its stand), its [`Load::rest`] the half of it that stands upright so turned: set down, it rests on
    /// its lowest side on the floor, not its middle (which would sink a standing frame half its height into the ground).
    /// Its middle is [`Load::above`] its carry's node there. One that stands so held (its long axis more than half
    /// upright, [`Load::lies_along`]) is carried [`STAND_LIFT`] above its carriers' feet, any other by its grips
    /// ([`Load::carried_at`]).
    pub fn held_at(&self, position: Vec3, turn: Quat) -> R<Load> {
        let mut l = Load { turn, ..*self };
        l.rest = l.held_half()?.y;
        l.above = position.y + turn.rotate(self.middle).map_err(pose_refusal)?.y;
        l.carried = if self.lies_along(turn)?.is_none() {
            STAND_LIFT
        } else {
            l.carried_at()?
        };
        Ok(l)
    }

    /// Height of the carry node above the carriers' feet (#5462). Subtract the turned grips' mean
    /// height above the middle from the chosen [`Load::grip`], allowing [`LOW_CLEAR`] under the load.
    /// A slot at the underside also raises the grips by [`Load::above`] (51 mm on a beam). If that
    /// would put the top above [`TOP_CLEAR`], try the same grip height measured from the middle,
    /// correcting for the slot offset. Else its node is at [`HEIGHT`] when that keeps its foot [`LOW_CLEAR`] off the
    /// floor, and otherwise its foot is at [`LOW_CLEAR`] and its top as high as it is (#8885): no load is carried
    /// with its foot under the floor.
    pub fn carried_at(&self) -> R<i64> {
        let g = self.turn.rotate(self.grip_mid).map_err(pose_refusal)?.y;
        let e = self.held_half()?.y;
        let node = (i128::from(self.grip) - i128::from(g))
            .max(i128::from(LOW_CLEAR) + i128::from(e) - i128::from(self.above));
        if node + i128::from(self.above) + i128::from(e) <= i128::from(TOP_CLEAR) {
            return Ok(node as i64);
        }
        // An off-centre slot may raise a load twice. If the same grip height
        // fits with its middle over the node, place the material there and
        // express that height back in this slot's frame.
        let centre =
            (i128::from(self.grip) - i128::from(g)).max(i128::from(LOW_CLEAR) + i128::from(e));
        if centre + i128::from(e) <= i128::from(TOP_CLEAR) {
            return i64::try_from(centre - i128::from(self.above)).map_err(|_| Refusal {
                name: "carry-grip-out-of-reach",
                detail: "the height of the held part is outside its frame".into(),
            });
        }
        let low = i128::from(LOW_CLEAR) + i128::from(e) - i128::from(self.above);
        i64::try_from(i128::from(HEIGHT).max(low)).map_err(|_| Refusal {
            name: "carry-grip-out-of-reach",
            detail: "the height of the held part is outside its frame".into(),
        })
    }

    /// Where the load rests when set down (0.135 C4): its middle over `c` (on the floor, in the floor's frame, µm)
    /// and its long axis along `q`'s +x. Its position and orientation in the floor's frame.
    pub fn resting(&self, c: Vec3, q: Quat) -> R<(Vec3, Quat)> {
        let o = q.then(self.turn).map_err(pose_refusal)?;
        let m = o.rotate(self.middle).map_err(pose_refusal)?;
        Ok((Vec3::new(c.x - m.x, c.y + self.rest - m.y, c.z - m.z), o))
    }

    /// The pose of the carry's node with the load held in its slot ([`Load::held`]) exactly where it lies at `lay` (its
    /// position and turn in the node's frame): its middle, turned so the held load keeps its turn (#5067: where a
    /// lift's track starts).
    pub fn lying(&self, lay: (Vec3, Quat)) -> R<(Vec3, Quat)> {
        let m = lay.1.rotate(self.middle).map_err(pose_refusal)?;
        let q = lay.1.then(inverse(self.turn)?).map_err(pose_refusal)?;
        Ok((Vec3::new(lay.0.x + m.x, lay.0.y + m.y, lay.0.z + m.z), q))
    }

    /// The load held in the carry's slot turned as it lies (`lay`) while the carry's node is turned to its carriers'
    /// line (`line`), as a take holds one (#8486): so its carriers keep their places along that line, whatever the angle
    /// between it and the load.
    pub fn held_as_it_lies(&self, lay: Quat, line: Quat) -> R<Load> {
        let turn = inverse(line)?.then(lay).map_err(pose_refusal)?;
        Ok(Load { turn, ..*self })
    }

    /// The load an entry states, read once at a world's start (#7136): `None` for an entry that states none ([`states_load`]),
    /// its load, or why the load it states does not read, so a world never starts carrying a kind it cannot read.
    pub fn stated(entry: &Json) -> Result<Option<Load>, String> {
        match Load::of(entry) {
            Ok(load) => Ok(Some(load)),
            Err(why) if states_load(entry) => Err(why),
            Err(_) => Ok(None),
        }
    }

    /// A load from its kind's entry (`souls-entry/1`): `geometry.bounds_mm`, the `grip` points and
    /// `state.carry_crew` (else `state.hold_crew`). An entry with no bounds, or fewer than two grips apart along one of
    /// its sides, is not a load.
    pub fn of(entry: &Json) -> Result<Load, String> {
        let bounds: Vec<i64> = entry
            .get("geometry")
            .and_then(|g| g.get("bounds_mm"))
            .and_then(Json::arr)
            .ok_or("a load states geometry.bounds_mm")?
            .iter()
            .map(|v| match v {
                Json::Int(n) => i64::try_from(*n).map_err(|_| "geometry.bounds_mm: a side in mm"),
                _ => Err("geometry.bounds_mm: a side in mm"),
            })
            .collect::<Result<_, _>>()?;
        let [w, h, d] = bounds[..] else {
            return Err("geometry.bounds_mm are three sides".into());
        };
        let sides = [w, h, d];
        let longest = (0..3).max_by_key(|i| (sides[*i], 3 - *i)).unwrap_or(2);
        // Every grip's point in its own frame, mm.
        let grips_mm: Vec<[i64; 3]> = entry
            .get("points")
            .and_then(Json::obj)
            .unwrap_or(&[])
            .iter()
            .filter(|(_, p)| p.get("role").and_then(Json::str) == Some("grip"))
            .filter_map(|(_, p)| {
                let at = p.get("at_mm").and_then(Json::arr)?;
                let c = |k: usize| match at.get(k)? {
                    Json::Int(n) => i64::try_from(*n).ok(),
                    _ => None,
                };
                Some([c(0)?, c(1)?, c(2)?])
            })
            .collect();
        // #8885: a stated load is carried along the side its grips are on, the one on which its outermost grips are
        // farthest apart; its longest side only breaks a tie. So grips at the two ends of a level side carry a tall
        // thing standing, and grips up its height lay it lengthways. An entry that states no load keeps its longest
        // side, so grip points alone never make one ([`Load::stated`]).
        let apart = |i: usize| {
            let at = grips_mm.iter().map(|g| g[i]);
            at.clone().max().unwrap_or(0) - at.min().unwrap_or(0)
        };
        let axis = if states_load(entry) {
            (0..3)
                .max_by_key(|i| (apart(*i), *i == longest, sides[*i], 3 - *i))
                .unwrap_or(longest)
        } else {
            longest
        };
        let across = (0..3)
            .filter(|i| *i != axis)
            .map(|i| sides[i])
            .max()
            .unwrap_or(0);
        // The entry's frame: x and z centred, y from the floor up (docs/soul-actions/entry/places.md).
        let middle = if axis == 1 { h / 2 } else { 0 };
        // Each grip along its length from its middle, and its point in its own frame (µm), in order along it.
        let mut points: Vec<(i64, Vec3)> = grips_mm
            .iter()
            .map(|at| {
                (
                    (at[axis] - middle) * 1000,
                    Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000),
                )
            })
            .collect();
        points.sort_by_key(|(a, _)| *a);
        let along: Vec<i64> = points.iter().map(|(a, _)| *a).collect();
        let (Some(&(back, b_at)), Some(&(front, f_at))) = (points.first(), points.last()) else {
            return Err("a load names its grip points (points with role grip and at_mm)".into());
        };
        if front <= back {
            return Err("a load's outermost grip points are apart along one of its sides".into());
        }
        let mut inner = [None; INNER];
        let between = &along[1..along.len() - 1];
        for (k, g) in between.iter().take(INNER).enumerate() {
            inner[k] = Some(*g);
        }
        // 0.135 C6: how many carry it is its own field, so a part one holds standing can take four to carry.
        let count = |field| {
            entry
                .get("state")
                .and_then(|s| s.get(field))
                .and_then(|c| c.get("default"))
        };
        let crew = match count("carry_crew").or_else(|| count("hold_crew")) {
            Some(Json::Int(n)) => u64::try_from(*n)
                .map_err(|_| "state.carry_crew (else state.hold_crew) is a count")?,
            _ => 2,
        };
        // Its longest side onto the carry's +x (0.135 C4): x stays; z by a quarter turn about y; y laid flat, by the
        // turn that takes y to x, x to z and z to y, so its wider side lies across as `half_width` has it.
        let (turn, up) = match axis {
            0 => (Ok(Quat::IDENTITY), h),
            1 => (Quat::new(1 << 29, -(1 << 29), -(1 << 29), -(1 << 29)), d),
            _ => (Quat::from_yaw_mdeg(90_000), h),
        };
        let mut load = Load {
            half_length: sides[axis] * 500,
            half_width: across * 500,
            grips: [back, front],
            inner,
            crew,
            turn: turn.map_err(|e| format!("a load's turn: {e:?}"))?,
            middle: Vec3::new(0, h * 500, 0),
            rest: up * 500,
            long: match axis {
                0 => Vec3::new(w * 500, 0, 0),
                1 => Vec3::new(0, h * 500, 0),
                _ => Vec3::new(0, 0, d * 500),
            },
            half: Vec3::new(w * 500, h * 500, d * 500),
            carried: HEIGHT,
            above: 0,
            // E210: the middle of its end grips from its middle (`middle` below), µm.
            grip: HEIGHT,
            grip_mid: Vec3::new(
                (b_at.x + f_at.x) / 2,
                (b_at.y + f_at.y) / 2 - h * 500,
                (b_at.z + f_at.z) / 2,
            ),
        };
        load.carried = load
            .carried_at()
            .map_err(|e| format!("a load's height: {e:?}"))?;
        Ok(load)
    }

    /// What it takes up as it is held turned [`Load::turn`] (0.135 C7), about its middle at the carry's slot: half its
    /// extent along the carry (x), up (y) and across (z), µm, the bounds of its turned corners.
    pub fn held_half(&self) -> R<Vec3> {
        let h = self.half;
        let mut e = Vec3::ZERO;
        for k in 0..8 {
            let s = |b: i64, v: i64| if k & b == 0 { v } else { -v };
            let c = self
                .turn
                .rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
                .map_err(pose_refusal)?;
            e = Vec3::new(e.x.max(c.x.abs()), e.y.max(c.y.abs()), e.z.max(c.z.abs()));
        }
        Ok(e)
    }

    /// At recovery use the recorded carry node above its verified floor for both support
    /// and collision checks, even when the carry never reached its cruising height.
    pub fn at_height(mut self, node_y: i64, floor: i64) -> Self {
        self.carried = node_y - floor;
        self
    }

    /// Its outline as it is held, as a load to draw on the plan ([`outline`]), and the heights it spans, µm above its
    /// carriers' feet: its middle [`Load::above`] its node at [`Load::carried`] (0.135 C7).
    pub fn as_held(&self) -> R<(Load, [i64; 2])> {
        let e = self.held_half()?;
        let plan = Load {
            half_length: e.x,
            half_width: e.z,
            ..*self
        };
        let middle = self.carried + self.above;
        Ok((plan, [middle - e.y, middle + e.y]))
    }

    /// Where a carrier at the grip `along` its length (µm from its middle) holds it: the middle of its two hands, each
    /// [`grips::HAND_HALF`] from the grip and kept within its length, as [`grips::assign`] places them (#5067). A grip
    /// nearer its end than a hand's width is held that much nearer its middle (a timber bundle's end grip, 0.1 m), so
    /// the lift's checks and a seating's measure a carrier's reach to the same place.
    pub fn hold_along(&self, along: i64) -> i64 {
        let h = self.half_length;
        ((along - grips::HAND_HALF).clamp(-h, h) + (along + grips::HAND_HALF).clamp(-h, h)) / 2
    }

    /// How far beyond its end grip each end carrier stands, µm, the back's then the front's (#5067; E202, #5424: each
    /// end by itself). [`REACH`] for a load that blocks a walking body where it is set down (a body's ground keeps
    /// 0.34 m from it: nearer, its own carriers would stand on none). For one too low to block (a beam, a rail, a
    /// cloth, a frame laid flat): as near as [`REACH_NEAR`], so its far hand is 0.35 m ahead of it and it stands
    /// upright, but never nearer that end of the load than [`END_CLEAR`] beyond it, so no part of its body stands on
    /// the load's outline (the load is not carried through its carrier, nor taken from on top of it: a lying frame's
    /// grips are 0.13 m and 0.32 m in from its ends). B9's board, of no entry, keeps [`REACH`].
    pub fn reach(&self) -> [i64; 2] {
        let low = self.rest > 0 && 2 * self.rest <= crate::ground::BODY_LOW * 1000;
        if !low {
            return [REACH; 2];
        }
        let end = |over: i64| (over + END_CLEAR).max(REACH_NEAR);
        [
            end(self.half_length + self.grips[0]),
            end(self.half_length - self.grips[1]),
        ]
    }

    /// Where its back and front carriers stand along the carry, from its middle: [`Load::reach`] beyond each grip.
    pub fn places(&self) -> [i64; 2] {
        let [b, f] = self.reach();
        [self.grips[0] - b, self.grips[1] + f]
    }

    /// How many carriers it takes at most (0.135 C5): one at each grip.
    pub fn most(&self) -> usize {
        2 + self.inner.iter().flatten().count()
    }

    /// Where its side carriers stand (0.135 C5), in join order: each beside its grip between the ends, from the back
    /// toward the front, [`SIDE_REACH`] off its side, the first on its + side, then alternating. Each `[along, across]`
    /// from its middle, µm, in the carry's frame: along its +x, from the back toward the front, and across its +z.
    pub fn side_places(&self) -> Vec<[i64; 2]> {
        let off = self.half_width + SIDE_REACH;
        self.inner
            .iter()
            .flatten()
            .enumerate()
            .map(|(k, g)| [*g, if k % 2 == 0 { off } else { -off }])
            .collect()
    }

    /// A place on the plan `[along, across]` from the load's middle at `middle` (µm), along its axis `a` (from the back
    /// toward the front) and across it (+ to `a`'s left: `[-a.z, a.x]`): where a refusal says to stand (E202).
    pub fn stand_at(middle: Xz, a: Xz, [along, across]: [i64; 2]) -> Xz {
        let (l, u) = (len(a), scale(a, along, len(a)));
        let n = scale([-a[1], a[0]], across, l);
        [middle[0] + u[0] + n[0], middle[1] + u[1] + n[1]]
    }

    /// Whether it is held the other way round ([`Load::reversed`]): its own + end at the carry's back.
    fn turned_round(&self) -> bool {
        self.turn.rotate(self.long).is_ok_and(|v| v.x < 0)
    }

    /// Its grips between its ends ([`Load::inner`], µm along the carry from its middle) in its own order, from its own
    /// − end (E202, #5424: `side 1` first, whichever way round it is held).
    pub fn inner_own(&self) -> Vec<i64> {
        let mut v: Vec<i64> = self.inner.iter().flatten().copied().collect();
        if self.turned_round() {
            v.reverse();
        }
        v
    }

    /// The name of its grip `k` in its own order (0 its own − end's, its last its own + end's) in `names` (its kind's
    /// grips in that order, [`grips::grips_of`]); `its grip` when its kind names none there.
    fn grip_name(names: &[grips::Grip], k: usize) -> &str {
        names.get(k).map_or("its grip", |g| g.name.as_str())
    }

    /// The checks before the lift of its side carriers (0.135 C5), after [`Load::check`]'s: `crew` carriers, more than
    /// its grips refused `carry-crew-too-large`; and each side carrier in `sides` (in join order, where it stands on the
    /// open ground's plan, µm) within [`GRIP_REACH`] of where it holds the load ([`Load::hold_along`] its grip, at the
    /// load's edge as it is held on the side it stands: [`grips::assign`]'s contact, #5067), or refused
    /// `carry-grip-out-of-reach`, naming it, its grip (by its point name in `names`, its kind's grips in its own order)
    /// and where to stand: beside that grip, [`SIDE_REACH`] off the load's side it is on. The sides hold the grips between
    /// the ends in order along the load ([`pair_sides`], E202, #7604). The load's middle at `middle`,
    /// its grips along `axis` (the front's and the back's line when none), from the back at `back` toward the front at
    /// `front`.
    #[allow(clippy::too_many_arguments)]
    pub fn check_sides(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        sides: &[(Id, Xz)],
        names: &[grips::Grip],
    ) -> R<()> {
        self.side_grips(crew, front, back, middle, axis, sides, names)
            .map_err(NoLift::said)
    }

    /// [`Load::check_sides`], a carrier out of reach of its grip told as a fact beside its words ([`OffGrip`], #8833).
    #[allow(clippy::too_many_arguments)]
    pub fn side_grips(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        sides: &[(Id, Xz)],
        names: &[grips::Grip],
    ) -> Result<(), NoLift> {
        if crew > self.most() {
            return Err(NoLift::Refused(Refusal {
                name: "carry-crew-too-large",
                detail: format!("{crew} carrying; it has {} grips", self.most()),
            }));
        }
        let a = axis.unwrap_or([front[0] - back[0], front[1] - back[1]]);
        let l = len(a);
        // Its edge as it is held: half what it takes up across the carry, not the larger of its other two sides (a
        // beam's 51 mm, not its 102 mm height).
        let across = self.held_half()?.z;
        let own = self.inner_own();
        // Paired as `grips::assign` pairs them at the lift (one rule, the same measure): each grip where it will be held,
        // the load's middle between the front and the back, and each side along their line from their middle
        // (`Carry::place_of`'s along).
        let line = [front[0] - back[0], front[1] - back[1]];
        let mid = [(front[0] + back[0]) / 2, (front[1] + back[1]) / 2];
        let along_of = |at: Xz| {
            let d = [at[0] - mid[0], at[1] - mid[1]];
            let dot =
                i128::from(line[0]) * i128::from(d[0]) + i128::from(line[1]) * i128::from(d[1]);
            i64::try_from(dot / i128::from(len(line).max(1))).unwrap_or(0)
        };
        // Which side of the line each stands on, and each grip lies on, as it is held (`grips::assign`'s measure).
        let side_of = |at: Xz| {
            let d = [at[0] - mid[0], at[1] - mid[1]];
            let cross =
                i128::from(line[0]) * i128::from(d[1]) - i128::from(line[1]) * i128::from(d[0]);
            i64::try_from(cross / i128::from(len(line).max(1))).unwrap_or(0)
        };
        let held = self.held().map_err(NoLift::Refused)?;
        let lies = |k: usize| -> i64 {
            names
                .get(k + 1)
                .and_then(|g| held.1.rotate(g.at).ok())
                .map_or(0, |p| p.z + held.0.z)
        };
        let own_at: Vec<(i64, i64)> = own.iter().enumerate().map(|(k, a)| (*a, lies(k))).collect();
        let stood: Vec<(i64, i64)> = sides
            .iter()
            .map(|(_, at)| (along_of(*at), side_of(*at)))
            .collect();
        let paired = pair_sides_across(&own_at, &stood);
        for ((who, at), k) in sides.iter().zip(paired.iter().copied()) {
            // A side with no grip on the side it stands while one is free on the other holds nothing where it is:
            // refused, with the place beside the free grip (a load with fewer grips than sides was refused above).
            let Some(k) = k else {
                let Some(free) = (0..own.len()).find(|j| !paired.contains(&Some(*j))) else {
                    continue;
                };
                let sign = if own_at[free].1 < 0 { -1 } else { 1 };
                let off = sign * (self.half_width + SIDE_REACH);
                let to = Load::stand_at(middle, a, [own[free], off]);
                return Err(NoLift::OffGrip(OffGrip {
                    name: "carry-grip-out-of-reach",
                    words: format!(
                        "the side carrier {} has no grip on the side of the load it stands on: each grip there is \
                         another carrier's; {} on its other side is free, held from ({}, {}) mm",
                        replica::world_model::show(*who),
                        Load::grip_name(names, free + 1),
                        to[0] / 1000,
                        to[1] / 1000,
                    ),
                    who: Holder::Side(*who),
                    to,
                }));
            };
            let along = own[k];
            let u = scale(a, self.hold_along(along), l);
            let grip = [middle[0] + u[0], middle[1] + u[1]];
            // Its edge on the carrier's side: across the axis by half the load's extent that way.
            let d = [at[0] - grip[0], at[1] - grip[1]];
            let plus =
                i128::from(a[0]) * i128::from(d[1]) - i128::from(a[1]) * i128::from(d[0]) > 0;
            let sign = if plus { 1 } else { -1 };
            let n = scale([-a[1], a[0]], across, l);
            let edge = [grip[0] + sign * n[0], grip[1] + sign * n[1]];
            let off = len([at[0] - edge[0], at[1] - edge[1]]);
            if off > GRIP_REACH {
                let to = Load::stand_at(middle, a, [along, sign * (self.half_width + SIDE_REACH)]);
                return Err(NoLift::OffGrip(OffGrip {
                    name: "carry-grip-out-of-reach",
                    words: format!(
                        "the side carrier {} stands {} mm from {}, its grip between its ends in order along the load, at ({}, {}) \
                         mm; at most {} mm",
                        replica::world_model::show(*who),
                        off / 1000,
                        Load::grip_name(names, k + 1),
                        edge[0] / 1000,
                        edge[1] / 1000,
                        GRIP_REACH / 1000,
                    ),
                    who: Holder::Side(*who),
                    to,
                }));
            }
        }
        Ok(())
    }

    /// The checks before the lift (see the module's notes): `crew` carriers, the front at `front` and the back at
    /// `back`, the load's middle at `middle` (each the open ground's plan, µm), its grips along `axis` on the plan from
    /// the back toward the front ([`Load::lies_along`]; the carriers' own line when it stands); and, if the lift names
    /// one, the front's destination `to` and the fixed geometry on the way, straight or turning (0.135 R2).
    /// `carry-crew-too-small`, `carry-grip-out-of-reach`, `carry-load-blocked`, `carry-unproven`. A way that turns it,
    /// when the straight way clips: where its carriers stand at each pose ([`turn::turn_way`]).
    pub fn check(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        to: Option<(Xz, &Fixed)>,
    ) -> R<Option<Vec<turn::Ends>>> {
        self.check_lift(crew, front, back, middle, axis, &[])?;
        match to {
            Some((to, fixed)) => self.way_to(fixed, front, back, to),
            None => Ok(None),
        }
    }

    /// [`Load::check`] but the way: its crew and its grips, each end carrier within [`GRIP_REACH`] of where it holds
    /// the load ([`Load::hold_along`] its grip). worldd's engine has the way ([`Load::way_to`]) found off the clock and
    /// answers the lift when it comes back.
    pub fn check_lift(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        names: &[grips::Grip],
    ) -> R<()> {
        self.lift_grips(crew, front, back, middle, axis, names)
            .map_err(NoLift::said)
    }

    /// [`Load::check_lift`], an end carrier out of reach of its grip told as a fact beside its words ([`OffGrip`],
    /// #8833).
    pub fn lift_grips(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        names: &[grips::Grip],
    ) -> Result<(), NoLift> {
        if (crew as u64) < self.crew {
            return Err(NoLift::Refused(Refusal {
                name: "carry-crew-too-small",
                detail: format!("{crew} carrying; it takes {}", self.crew),
            }));
        }
        let d = [front[0] - back[0], front[1] - back[1]];
        // 0.135 C4: the grips lie along the load's own long axis, so carriers beside it are not at its grips. #5067:
        // each is measured to where it holds the load (`Load::hold_along`), as its hold is said and a seating checks it.
        let a = axis.unwrap_or(d);
        // E202: each end's grip by its point name, its own − end's first; held the other way round, the front holds it.
        let last = names.len().saturating_sub(1);
        let (fk, bk) = if self.turned_round() {
            (0, last)
        } else {
            (last, 0)
        };
        let [b_at, f_at] = self.places();
        // #8446: a crew of two at a lying load's two opposed side holds is measured to those contacts, where its
        // hands will be said to be, and told to stand beside them.
        let side = match axis {
            Some(_) if crew == 2 => self.side_holds(names)?,
            _ => None,
        };
        for (who, end, at, along, k, place) in [
            (
                "front",
                Holder::Front,
                front,
                self.hold_along(self.grips[1]),
                fk,
                f_at,
            ),
            (
                "back",
                Holder::Back,
                back,
                self.hold_along(self.grips[0]),
                bk,
                b_at,
            ),
        ] {
            let grip = match side {
                Some(pair) => Load::stand_at(middle, a, pair[k]),
                None => {
                    let u = scale(a, along, len(a));
                    [middle[0] + u[0], middle[1] + u[1]]
                }
            };
            let off = len([at[0] - grip[0], at[1] - grip[1]]);
            if off > GRIP_REACH {
                let station = match side {
                    Some(pair) => self.beside(pair[k])?,
                    None => [place, 0],
                };
                let p = Load::stand_at(middle, a, station);
                return Err(NoLift::OffGrip(OffGrip {
                    name: "carry-grip-out-of-reach",
                    words: format!(
                        "the {who} stands {} mm from {} at ({}, {}) mm; at most {} mm",
                        off / 1000,
                        Load::grip_name(names, k),
                        grip[0] / 1000,
                        grip[1] / 1000,
                        GRIP_REACH / 1000,
                    ),
                    who: end,
                    to: p,
                }));
            }
        }
        Ok(())
    }

    /// A pair of authored holds on opposite sides, measured in the level load frame.
    fn lateral_pair(&self, names: &[grips::Grip]) -> R<Option<[Xz; 2]>> {
        let [a, b] = names else { return Ok(None) };
        if a.hand_offsets.is_none() || b.hand_offsets.is_none() {
            return Ok(None);
        }
        let plan = |g: &grips::Grip| -> R<Xz> {
            let p = self
                .turn
                .rotate(g.at.minus(self.middle).map_err(pose_refusal)?)
                .map_err(pose_refusal)?;
            Ok([p.x, p.z])
        };
        let (a, b) = (plan(a)?, plan(b)?);
        Ok((a[1].signum() * b[1].signum() < 0).then_some([a, b]))
    }

    /// Whether two explicit grip pairs approach the load from opposite sides.
    pub fn has_side_pair(&self, names: &[grips::Grip]) -> R<bool> {
        self.lateral_pair(names).map(|v| v.is_some())
    }

    /// The two opposed side holds a crew of two lifts it by where it lies (#8446): each hold's contact, the middle of
    /// its two authored hands, `[along, across]` from the load's middle in the level load frame as it is held (µm), in
    /// its kind's own order (`names`, [`grips::grips_of`]). None unless its kind states exactly two holds, both with
    /// authored hands, on opposite sides of its long axis, and the load's middle lies inside its four hand points on
    /// the plan by [`SIDE_SUPPORT`]: two holds at one end, or in a line that passes beside its middle, do not bear it
    /// level, and such a load is lifted by its ends or not at all.
    pub fn side_holds(&self, names: &[grips::Grip]) -> R<Option<[Xz; 2]>> {
        let Some(pair) = self.lateral_pair(names)? else {
            return Ok(None);
        };
        let mut hands: Vec<Xz> = Vec::with_capacity(4);
        for g in names {
            for o in g.hand_offsets.into_iter().flatten() {
                let at =
                    g.at.plus(o)
                        .and_then(|p| p.minus(self.middle))
                        .map_err(pose_refusal)?;
                let p = self.turn.rotate(at).map_err(pose_refusal)?;
                hands.push([p.x, p.z]);
            }
        }
        Ok(inside_by(&hands, SIDE_SUPPORT).then_some(pair))
    }

    /// Where a carrier stands for the side hold whose contact is `hold` (`[along, across]` from the load's middle,
    /// [`Load::side_holds`]): beside it, [`SIDE_REACH`] off the load's side the hold is on.
    pub fn beside(&self, hold: Xz) -> R<Xz> {
        Ok([
            hold[0],
            hold[1].signum() * (self.held_half()?.z + SIDE_REACH),
        ])
    }

    /// Where its two carriers stand for its side holds ([`Load::side_holds`], none when it has none), the back's then
    /// the front's, on the plan (µm): the load's middle at `middle`, its long axis along `axis` from the back toward
    /// the front. What a refusal of a side lift says next (#8446).
    pub fn side_stations(&self, names: &[grips::Grip], middle: Xz, axis: Xz) -> R<Option<[Xz; 2]>> {
        let Some(pair) = self.side_holds(names)? else {
            return Ok(None);
        };
        let (fk, bk) = if self.turned_round() { (0, 1) } else { (1, 0) };
        Ok(Some([
            Load::stand_at(middle, axis, self.beside(pair[bk])?),
            Load::stand_at(middle, axis, self.beside(pair[fk])?),
        ]))
    }

    /// The way for its front from `front` to `to`, its back at `back` (the open ground's plan, µm), past `fixed`:
    /// none when the straight way is clear, else one that turns it (0.135 R2, [`turn::turn_way`]: where its carriers
    /// stand at each pose), or `carry-load-blocked` or `carry-unproven`. A sweep and a search, so worldd runs it off
    /// the clock.
    pub fn way_to(&self, fixed: &Fixed, front: Xz, back: Xz, to: Xz) -> R<Option<Vec<turn::Ends>>> {
        let span = len([front[0] - back[0], front[1] - back[1]]);
        let met = match sweep_met(&[back, front, to], fixed, self, span) {
            Ok(Ok(_)) => return Ok(None),
            Ok(Err(met)) => Some(met),
            // A way shorter than the carriers stand apart is not swept; the search answers it.
            Err(_) => None,
        };
        // #8885: when no way that turns it is found either, the refusal also says what the straight way met, with
        // both heights, the load's as carried and the box's: short, so the whole fits an answer's detail.
        turn::turn_way(self, fixed, front, back, to, turn::BUDGET)
            .map(Some)
            .map_err(|r| match (r.name, &met) {
                ("carry-load-blocked" | "carry-unproven", Some(m)) => Refusal {
                    name: r.name,
                    detail: format!(
                        "{}; straight on, the load, from {} to {} mm above the floor, meets the box at ({}, {}) mm, {}",
                        r.detail,
                        m.held[0] / 1000,
                        m.held[1] / 1000,
                        m.fixed[0][0] / 1000,
                        m.fixed[0][1] / 1000,
                        span_words(m.span)
                    ),
                },
                _ => r,
            })
    }
}
