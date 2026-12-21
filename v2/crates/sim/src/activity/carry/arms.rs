//! Which points of a part its holder's hands reach (#9225): the world says no hand point ([`super::grips`]) farther
//! from the body it belongs to than that body's arm is long. A holder is admitted by the grip between its hands
//! ([`super::GRIP_REACH`], its standing reach); this is only where on the part its hands then are.
//!
//! - **The arm** ([`Reach::hand`]): [`ARM`] from its own shoulder, [`SHOULDER_SIDE`] to that side of a body that faces
//!   where it holds. For a point above its shoulders a body stands straight, on its toes ([`SHOULDER_HIGH`]); to one
//!   below them it bends and squats, its shoulders down to [`SHOULDER_LOW`] and up to [`BEND`] nearer, no more than the
//!   point is below them. All are the standard 1.75 m body's, scaled by the body's height; a larger class's bend is
//!   longer by what it reaches more, as every reach counted from its edge is.
//! - **Two hands closer, then one** ([`within`]): a pair with a hand out of reach moves along the line between its two
//!   points, on the part, to where both are in reach: as little as it can, no closer than [`BREADTH`]. Where that line
//!   has no such room, the two go off it together, as they are, toward the body, where the part goes on that way (a
//!   sheet held across the body); else they are abreast at the line's near end, across it, where the part is wide
//!   enough; else both points are the one in reach nearest where the pair was: one hand
//!   ([`super::grips::hands_of`]).
//! - **A part out of reach**: where a holder stands is not judged here. One admitted by its grip may stand too far from
//!   a part raised over its head for any hand on it; its hands are then where on the part they are nearest.
//! - **Hand over hand**: a part that slides past a body moves its hands' points out of reach again and again. The
//!   hands take hold [`AHEAD`] inside the reach where there is room, so they are said anew every few ticks, not at
//!   each. A pair the grips' own rule gives, once in reach by that much, is said as it was.

use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::Vec3;

use crate::slots::STANDARD_BUILD;
use crate::slots::hand_places::SHOULDER_HIGH;

/// How far a standard body's palm reaches from its shoulder, µm: its arm, 0.62 m, and the give of a hand on a part.
pub const ARM: i64 = 630_000;
/// How far each shoulder is from the body's middle, µm.
pub const SHOULDER_SIDE: i64 = 150_000;
/// How low above its feet a squatting body's shoulders come, µm.
pub const SHOULDER_LOW: i64 = 500_000;
/// How much nearer a bending body's shoulders come to what is below them, µm.
pub const BEND: i64 = 350_000;
/// The least distance between two hands on a part, µm: one hand's breadth.
pub const BREADTH: i64 = 100_000;
/// How far inside its reach a hand takes hold anew, µm.
pub const AHEAD: i64 = 80_000;
/// How finely a line on a part is read, µm.
const STEP: i64 = 10_000;

/// `v` µm of the standard body, scaled by `build`'s height; a hovering body's is the standard one.
fn scaled(build: Build, v: i64) -> i64 {
    if build.hover_mm > 0 {
        return v;
    }
    let h = i128::from(build.height_mm.max(0));
    i64::try_from(i128::from(v) * h / i128::from(STANDARD_BUILD.height_mm)).unwrap_or(i64::MAX)
}

fn hypot(a: i64, b: i64) -> i64 {
    let (a, b) = (i128::from(a), i128::from(b));
    i64::try_from((a * a + b * b).isqrt()).unwrap_or(i64::MAX)
}

/// A holder whose hands are asked for: where its feet are in the frame its load is held in, and its build.
#[derive(Clone, Copy, Debug)]
pub struct Holder {
    pub body: Id,
    pub feet: Vec3,
    pub build: Build,
}

/// What a holder's arms reach, all in the frame of its feet, µm: it faces `ahead`, the point it holds at.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    holder: Holder,
    /// The way it faces, on the plan, and that way's length; none for a point over its own feet.
    ahead: (i64, i64),
    long: i64,
}

impl Reach {
    pub fn new(holder: Holder, ahead: Vec3) -> Reach {
        let ahead = (ahead.x - holder.feet.x, ahead.z - holder.feet.z);
        Reach {
            holder,
            ahead,
            long: hypot(ahead.0, ahead.1),
        }
    }

    /// How far `p` is before the body and to its side (positive on the side of shoulder 1), µm.
    fn seen(&self, p: Vec3) -> (i64, i64) {
        let (x, z) = (p.x - self.holder.feet.x, p.z - self.holder.feet.z);
        if self.long == 0 {
            return (hypot(x, z), 0);
        }
        let [x, z, ax, az] = [x, z, self.ahead.0, self.ahead.1].map(i128::from);
        let by = |v: i128| i64::try_from(v / i128::from(self.long)).unwrap_or(i64::MAX);
        (by(x * ax + z * az), by(z * ax - x * az))
    }

    /// How far `p` is past what the hand at shoulder `side` (-1 or 1) reaches, µm; below 0 what its arm has left.
    fn past(&self, side: i64, p: Vec3) -> i64 {
        let build = self.holder.build;
        let up = p.y - self.holder.feet.y;
        let (before, aside) = self.seen(p);
        let (high, low) = (scaled(build, SHOULDER_HIGH), scaled(build, SHOULDER_LOW));
        // It leans no farther than it comes down: to a point level with its shoulders, or above them, not at all.
        let bend = scaled(build, BEND) + build.size.reach_more_mm() * 1000;
        let bend = bend.min((high - up).max(0));
        let across = hypot(
            (before.abs() - bend).max(0),
            aside - side * scaled(build, SHOULDER_SIDE),
        );
        let along = (up - high).max(low - up).max(0);
        hypot(across, along) - scaled(build, ARM)
    }

    /// The shoulders the hands at `a` and `b` belong to: each its own side, so its arms do not cross.
    fn sides(&self, [a, b]: [Vec3; 2]) -> [i64; 2] {
        if self.seen(b).1 >= self.seen(a).1 {
            [-1, 1]
        } else {
            [1, -1]
        }
    }

    /// How far the farther of two hands is past what its arm reaches, µm; below 0 what both arms have left. Two at one
    /// point are one hand, whichever is nearer.
    pub fn beyond(&self, hands: [Vec3; 2]) -> i64 {
        let [a, b] = hands;
        if a == b {
            return self.past(-1, a).min(self.past(1, a));
        }
        let [l, r] = self.sides(hands);
        self.past(l, a).max(self.past(r, b))
    }
}

/// Where `holder`'s two hands are on its load, given `usual`, its two points by the grips' own rule, and `now`, the
/// two last said (all in the load's own frame, µm). `place` takes a point of the load to the frame of the holder's
/// feet, and `on` says whether a point of the line through `usual` is still on the load.
///
/// `usual` when both are in reach, `now` while both still are, else the module's rule. `None` when `place` has no
/// place for them.
pub fn within(
    holder: Holder,
    usual: [Vec3; 2],
    now: [Vec3; 2],
    place: &dyn Fn(Vec3) -> Option<Vec3>,
    on: &dyn Fn(Vec3) -> bool,
) -> Option<[Vec3; 2]> {
    let [a, b] = usual;
    let middle = place(Vec3::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2))?;
    let reach = Reach::new(holder, middle);
    let beyond = |[a, b]: [Vec3; 2]| Some(reach.beyond([place(a)?, place(b)?]));
    let both = |hands, spare: i64| beyond(hands).is_some_and(|d| d <= -spare);
    // Its usual hands: at once when it holds by them already, or never held; else once they are well in reach.
    if both(usual, if now == usual { 0 } else { AHEAD }) {
        return Some(usual);
    }
    if now != usual && both(now, 0) {
        return Some(now);
    }
    let d = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let apart = hypot(hypot(d.x, d.y), d.z);
    if apart == 0 {
        // One hand by its entry (#8800): it has no line to move along.
        return Some(usual);
    }
    let along = |t: i64| {
        let s = |v: i64| i64::try_from(i128::from(v) * i128::from(t) / i128::from(apart)).ok();
        Some(Vec3::new(a.x + s(d.x)?, a.y + s(d.y)?, a.z + s(d.z)?))
    };
    // The line both ways from the pair, as far as it is on the load.
    let end = |way: i64| {
        let mut t = if way < 0 { 0 } else { apart };
        while along(t + way * STEP).is_some_and(on) {
            t += way * STEP;
        }
        t
    };
    let (first, last) = (end(-1), end(1));
    // The run of the line that the hand at shoulder `side` reaches with `spare`, the one nearest `to`.
    let run = |side: i64, to: i64, spare: i64| -> Option<(i64, i64)> {
        let ok = |t: i64| {
            let p = along(t).and_then(place);
            t <= last && p.is_some_and(|p| reach.past(side, p) <= -spare)
        };
        let far = |(lo, hi): (i64, i64)| (lo - to).max(to - hi).max(0);
        let (mut best, mut open) = (None::<(i64, i64)>, None::<i64>);
        let mut t = first;
        while t <= last + STEP {
            match (ok(t), open) {
                (true, None) => open = Some(t),
                (false, Some(lo)) => {
                    let one = (lo, t - STEP);
                    if best.is_none_or(|b| far(one) < far(b)) {
                        best = Some(one);
                    }
                    open = None;
                }
                _ => {}
            }
            t += STEP;
        }
        best
    };
    let want = BREADTH.min(apart);
    let [l, r] = reach.sides([place(a)?, place(b)?]);
    // The two, each as near its usual point as it can be, no closer than a breadth.
    let pair = |spare: i64| {
        let (one, two) = (run(l, 0, spare)?, run(r, apart, spare)?);
        let (mut p, mut q) = (0.clamp(one.0, one.1), apart.clamp(two.0, two.1));
        if q - p < want {
            // Whichever hand was brought in stays, and the other makes room for it.
            if p > 0 {
                q = (p + want).min(two.1);
            }
            p = (q - want).max(one.0);
        }
        (q - p >= want).then_some((p, q))
    };
    if let Some((p, q)) = pair(AHEAD).or_else(|| pair(0)) {
        return Some([along(p)?, along(q)?]);
    }
    // A part that goes on toward the body beside that line (a sheet held across it): the pair as it is, nearer.
    let level = hypot(d.x, d.z);
    let nearer = |way: i64, spare: i64| {
        let side = |t: i64, v: i64| {
            i64::try_from(i128::from(v) * i128::from(way * t) / i128::from(level)).ok()
        };
        let mut t = STEP;
        loop {
            let (x, z) = (side(t, -d.z)?, side(t, d.x)?);
            let hands = usual.map(|p| Vec3::new(p.x + x, p.y, p.z + z));
            if !hands.iter().all(|p| on(*p)) {
                return None;
            }
            if both(hands, spare) {
                return Some((t, hands));
            }
            t += STEP;
        }
    };
    let least = |spare: i64| {
        let ways = [-1, 1].into_iter().filter_map(|way| nearer(way, spare));
        ways.min_by_key(|(t, _)| *t).map(|(_, hands)| hands)
    };
    if level > 0
        && let Some(hands) = least(AHEAD).or_else(|| least(0))
    {
        return Some(hands);
    }
    // The point of the line nearest a shoulder, and the two hands abreast there, across the line.
    let near = |t: &i64| {
        let p = along(*t).and_then(place);
        p.map_or(i64::MAX, |p| reach.past(-1, p).min(reach.past(1, p)))
    };
    let here = along((first..=last).step_by(STEP as usize).min_by_key(near)?)?;
    let abreast = (level > 0).then(|| {
        let wide =
            |v: i64| v * (scaled(holder.build, SHOULDER_SIDE) / 1000) / (level / 1000).max(1);
        let (x, z) = (wide(-d.z), wide(d.x));
        [
            Vec3::new(here.x - x, here.y, here.z - z),
            Vec3::new(here.x + x, here.y, here.z + z),
        ]
    });
    let abreast = abreast.filter(|h| h.iter().all(|p| on(*p)));
    if let Some(h) = abreast.filter(|h| both(*h, 0)) {
        return Some(h);
    }
    // One hand, whichever is nearer.
    let half = apart / 2;
    let one = [-1, 1]
        .into_iter()
        .filter_map(|s| run(s, half, 0).map(|(lo, hi)| half.clamp(lo, hi)))
        .min_by_key(|t| (t - half).abs());
    if let Some(t) = one {
        return Some([along(t)?; 2]);
    }
    // None of it is in reach: where it stands, its hands are as near as they come, said anew when that is nearer.
    let best = abreast.unwrap_or([here; 2]);
    Some(if beyond(now)? <= beyond(best)? + 2 * STEP {
        now
    } else {
        best
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;
    use replica::kinds::sizes::Size;

    fn holder(size: Size, height_mm: i64) -> Holder {
        Holder {
            body: Id::new(Scope([7; 16]), 1).expect("an id"),
            feet: Vec3::ZERO,
            build: Build {
                size,
                height_mm,
                ..STANDARD_BUILD
            },
        }
    }

    /// The bodies that carry: small, standard, medium and large.
    fn bodies() -> [Holder; 4] {
        [
            holder(Size::Small, 1_500),
            holder(Size::Standard, 1_750),
            holder(Size::Medium, 1_950),
            holder(Size::Large, 2_200),
        ]
    }

    /// Whether `h`, facing along x, reaches both points `hands` of a part at `near` before it and `up` high.
    fn held(h: Holder, up: i64, near: i64, hands: [Vec3; 2]) -> bool {
        let at = |p: Vec3| Vec3::new(near + p.x, up, p.z);
        Reach::new(h, at(Vec3::new(130_000, 0, 0))).beyond(hands.map(at)) <= 0
    }

    /// A 2x4 4 m long held level at `up`, its near end `near` before the body's middle, the grip 0.13 m along it.
    fn hands(h: Holder, up: i64, near: i64, now: Option<[Vec3; 2]>) -> Option<[Vec3; 2]> {
        let at = |x: i64| Vec3::new(x, 0, 0);
        let usual = [at(30_000), at(230_000)];
        within(
            h,
            usual,
            now.unwrap_or(usual),
            &|p| Some(Vec3::new(near + p.x, up, 0)),
            &|p| (0..=4_000_000).contains(&p.x),
        )
    }

    #[test]
    fn at_every_height_each_point_said_is_within_the_bodys_arm() {
        for h in bodies() {
            // Where a carrier of its size stands from its grip.
            let near = 220_000 + h.build.size.reach_more_mm() * 1000;
            // The heights a bay and a shade are built at: a beam carried low and into its place, the carry's own, a
            // 2x4 and a sheet over the top. A part above its standing reach is refused to a body, so none is asked.
            let most = crate::slots::standing_reach(h.build);
            let heights = [551, 1_050, 1_094, 1_152, 1_514, 1_644, 1_825, 1_946, 2_000];
            for up in heights
                .map(|mm| mm * 1000)
                .into_iter()
                .filter(|up| *up <= most)
            {
                let what = format!("{:?} at {up}", h.build.size);
                let said = hands(h, up, near, None).unwrap_or_else(|| panic!("{what}: no hand"));
                assert!(held(h, up, near, said), "{what}: {said:?}");
            }
        }
    }

    #[test]
    fn a_body_leans_no_more_as_a_point_rises_to_its_shoulders() {
        for h in bodies() {
            let far = |up: i64| {
                let mut out = 0;
                while held(h, up, 0, [Vec3::new(out, 0, 0); 2]) {
                    out += 1_000;
                }
                out
            };
            let high = scaled(h.build, SHOULDER_HIGH);
            let near = [high - 2_000, high - 1_000, high, high + 1_000].map(far);
            assert!(
                near.windows(2).all(|w| (w[0] - w[1]).abs() <= 3_000),
                "{near:?}"
            );
        }
    }

    #[test]
    fn at_the_waist_the_hands_are_where_the_grips_rule_has_them() {
        for h in bodies() {
            let near = 220_000 + h.build.size.reach_more_mm() * 1000;
            let usual = [Vec3::new(30_000, 0, 0), Vec3::new(230_000, 0, 0)];
            for up in [1_050_000, 1_094_000] {
                assert_eq!(hands(h, up, near, None), Some(usual), "{:?}", h.build.size);
            }
        }
    }

    #[test]
    fn overhead_a_standard_body_keeps_two_hands_a_breadth_apart_or_more() {
        let h = bodies()[1];
        let [a, b] = hands(h, 1_950_000, 200_000, None).expect("in reach");
        assert!(b.x < 230_000, "the far hand came nearer: {b:?}");
        assert!(b.x - a.x >= BREADTH, "{a:?} {b:?}");
    }

    #[test]
    fn past_a_standing_body_the_hands_go_hand_over_hand_and_hold_between() {
        let h = bodies()[1];
        let (mut said, mut words) = (None, 0);
        // The 2x4 slides 1 m toward and over the body, 30 mm a tick, then back.
        let there = (0..34).chain((0..34).rev());
        for k in there {
            let near = 250_000 - k * 30_000;
            let next = hands(h, 1_950_000, near, said).expect("in reach");
            assert!(held(h, 1_950_000, near, next), "step {k}: {next:?}");
            words += usize::from(said.is_some_and(|s| s != next));
            said = Some(next);
        }
        assert!(words <= 34, "said {words} times in 68 ticks");
    }

    #[test]
    fn a_part_across_a_body_is_held_by_the_hand_whose_shoulder_is_near_enough() {
        // A beam 0.45 m before a standard body and 1.87 m up, held 0.2 m off its middle, as it is raised to its place:
        // it faces its grip, so its far shoulder is too far from the beam, and one hand holds.
        let h = bodies()[1];
        let place = |p: Vec3| Some(Vec3::new(450_000, 1_870_000, p.x));
        let on = |p: Vec3| p.x.abs() <= 1_800_000 && p.z.abs() <= 20_000;
        let at = |x: i64| Vec3::new(x, 0, 0);
        let usual = [at(100_000), at(300_000)];
        let said = within(h, usual, usual, &place, &on).expect("in reach");
        assert_ne!(said, usual);
        let there = said.map(|p| place(p).expect("a place"));
        let ahead = Vec3::new(450_000, 0, 200_000);
        assert!(Reach::new(h, ahead).beyond(there) <= 0, "{said:?}");
        assert_eq!(said[0], said[1], "one hand");
        // Held straight before it, each hand is within reach of its own shoulder.
        let usual = [at(-100_000), at(100_000)];
        assert_eq!(within(h, usual, usual, &place, &on), Some(usual));
    }

    #[test]
    fn a_sheet_held_across_a_body_is_held_nearer_its_edge_as_it_goes_overhead() {
        // A sheet 2.44 m by 1.22 m, its grip 0.3 m in from the end a standard body stands 45 mm off, facing it.
        let h = bodies()[1];
        let on = |p: Vec3| p.x.abs() <= 1_219_000 && p.z.abs() <= 610_000;
        let usual = [-100_000, 100_000].map(|z| Vec3::new(914_000, 0, z));
        let say = |up: i64| {
            let place = |p: Vec3| Some(Vec3::new(1_264_000 - p.x, up, p.z));
            let said = within(h, usual, usual, &place, &on).expect("in reach");
            let ahead = Vec3::new(350_000, 0, 0);
            assert!(Reach::new(h, ahead).beyond(said.map(|p| place(p).unwrap())) <= 0);
            said
        };
        assert_eq!(say(1_094_000), usual, "low, as its grip has them");
        let [a, b] = say(2_000_000);
        assert!(a.x > usual[0].x && a.x == b.x, "both nearer: {a:?} {b:?}");
        assert_eq!([a.z, b.z], usual.map(|p| p.z), "as far apart as before");
    }

    #[test]
    fn a_line_with_room_for_one_hand_takes_one_and_one_out_of_reach_its_near_end() {
        let h = bodies()[1];
        // A 60 mm long piece overhead: one hand.
        let at = |x: i64| Vec3::new(x, 0, 0);
        let usual = [at(0), at(200_000)];
        let on = |p: Vec3| (0..=200_000).contains(&p.x) && p.z.abs() <= 20_000;
        let say = |near: i64| {
            let place = |p: Vec3| Some(Vec3::new(near + p.x, 1_950_000, 0));
            within(h, usual, usual, &place, &on)
        };
        let [a, b] = say(300_000).expect("one hand");
        assert_eq!(a, b);
        assert_eq!(say(600_000), Some([at(0); 2]));
    }

    #[test]
    fn a_sheet_over_the_head_is_held_with_the_hands_abreast_at_its_edge() {
        let h = bodies()[1];
        // Its near edge 0.3 m before the body, the grip's two hands one behind the other, 2.0 m up.
        let at = |x: i64, z: i64| Vec3::new(x, 0, z);
        let usual = [at(20_000, 0), at(220_000, 0)];
        let on = |p: Vec3| (0..=2_400_000).contains(&p.x) && p.z.abs() <= 600_000;
        let place = |p: Vec3| Some(Vec3::new(300_000 + p.x, 2_000_000, p.z));
        let said = within(h, usual, usual, &place, &on).expect("a place");
        assert_eq!(said.map(|p| (p.x, p.z.abs())), [(0, 150_000); 2]);
        let there = said.map(|p| place(p).expect("a place"));
        assert!(Reach::new(h, Vec3::new(420_000, 0, 0)).beyond(there) <= 0);
    }
}
