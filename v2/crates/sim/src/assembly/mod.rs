//! The way of a part between its place and its crew's hands (#8511). One rule, both directions: a part enters or
//! leaves its place on a planned track of at most three straight legs (a rise, a level slide, a lowering; the same
//! legs the other way round going in). Every leg is swept against installed material, the ground's fixed boxes and
//! every seated part but the one that moves, at each [`SWEEP_STEP`] of the way and at the height the part has there;
//! touching is not meeting, so a part slides on the top of what bears it. At each turn of the track and at its end in
//! the hands every carrier reaches its grip (the caller's reach test: one reach number, read in one place).
//!
//! Planning writes nothing and reads no tree: boxes, a load, two poses and a reach test go in; the legs come out, or
//! what was in the way ([`Blocked`]). No kind is named and no assembly is exempt: what a part rests on is passed only
//! because touching is not meeting.
//!
//! What a part is seated in ([`seated_in`]: a box it is already inside where it sits, as a rail is inside the bounds
//! of the post it is notched into) it may leave, as a carry's first step may leave what its load began in: such a box
//! is passed until the part is first clear of it, and counts like any other from then on. A track is always judged
//! in the direction out of the place, so going in is the same track and the same judgment.
//!
//! The candidates, tried in this order, the first clear one taken:
//! 1. straight from the place to the hands;
//! 2. up by [`LIFT`] (or to the hands' height when that is higher), across level, then down;
//! 3. down by [`LIFT`] (or to the hands' height when that is lower), across level, then up;
//! 4. straight to where its carriers hold it off their middle ([`Ask::held`]: over or under its place, as a take
//!    holds a part it lifts straight up), when the caller gives that.
//!
//! A track whose level leg is longer than a standing carrier's reach is not found here: its crew walks with the part,
//! which is a fed set-in run the other way (worldd's `assembly::fed`).
//!
//! Cost: at most three candidates of three legs, each leg one outline test per [`SWEEP_STEP`] through the boxes'
//! cells: about 60 tests a metre of track, once per unseat or put, none per tick.

use replica::effects::Refusal;
use replica::pose::{Quat, Vec3};

use crate::activity::carry::{Fixed, Load, SWEEP_STEP, between, outline_at, overlap};

/// A carry node's position and turn on its ground, µm.
pub type Pose = (Vec3, Quat);

/// How far a part is raised off what bears it, or lowered from under it, before it goes across, µm.
pub const LIFT: i64 = 20_000;

/// What a track is planned from.
pub struct Ask<'a> {
    /// Installed material as the part's carriers meet it: the ground's fixed boxes and every seated part, without
    /// the part that moves.
    pub fixed: &'a Fixed,
    pub load: &'a Load,
    /// The carriers' floor, y µm in the ground's frame: what `fixed`'s heights are measured from.
    pub floor: i64,
    /// The carry's node with the part in its place.
    pub place: Pose,
    /// The carry's node with the part in its crew's hands.
    pub hands: Pose,
    /// The carry's node with the part held off its carriers' middle, when they may hold it so: tried last.
    pub held: Option<Pose>,
    /// Whether every carrier reaches its grip with the node there.
    pub reach: &'a dyn Fn(Pose) -> Result<(), Refusal>,
}

/// A planned track: the poses the node goes through after the place, and whether the last is [`Ask::held`] (the part
/// held off its carriers' middle) and not [`Ask::hands`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    pub legs: Vec<Pose>,
    pub held: bool,
}

/// Why no track was found: the box of `fixed` the straight way meets and where the node is then, and the first reach
/// refused on a way that was clear of material.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub met: Option<(usize, Pose)>,
    pub reach: Option<Refusal>,
    /// A pose that could not be made (a turn with no blend): the plan is refused, never guessed.
    pub pose: Option<Refusal>,
}

/// Whether `load`, its node at `at`, is inside box `k` of `fixed`: their outlines overlap and their heights meet
/// (touching is neither).
fn inside(fixed: &Fixed, load: &Load, floor: i64, at: Pose, k: usize) -> Result<bool, Refusal> {
    let (q, band) = outline_at(load, at, floor)?;
    let [lo, hi] = fixed.heights[k];
    Ok(lo < band[1] && hi > band[0] && overlap(&q, &fixed.quads[k]))
}

/// The boxes of `fixed` that `load` is inside with its node at `place`: what it is seated in, by index.
pub fn seated_in(
    fixed: &Fixed,
    load: &Load,
    floor: i64,
    place: Pose,
) -> Result<Vec<usize>, Refusal> {
    let mut out = Vec::new();
    for k in 0..fixed.quads.len() {
        if inside(fixed, load, floor, place, k)? {
            out.push(k);
        }
    }
    Ok(out)
}

/// The first box of `fixed` that `load` meets as its node goes straight from `a` to `b`, its turn blended, and the
/// node's pose there: its outline at every [`SWEEP_STEP`], at the height it has there, against every box it does not
/// pass over or under. The same reading as `carry::node_way`, naming the box by its index. `passed`: the boxes it is
/// still inside from its place ([`seated_in`]), not met; each is dropped at the first sample clear of it.
pub fn meets(
    fixed: &Fixed,
    load: &Load,
    floor: i64,
    a: Pose,
    b: Pose,
    passed: &mut Vec<usize>,
) -> Result<Option<(usize, Pose)>, Refusal> {
    let d = |p: i64, q: i64| i128::from(p - q).pow(2);
    let far = (d(a.0.x, b.0.x) + d(a.0.y, b.0.y) + d(a.0.z, b.0.z)).isqrt();
    // A turn moves its ends: counted as a quarter circle of its half length at most.
    let swing = if a.1 == b.1 {
        0
    } else {
        i128::from(load.half_length) * 2
    };
    let n = i64::try_from((far + swing) / i128::from(SWEEP_STEP) + 1).unwrap_or(i64::MAX);
    for k in 0..=n {
        let at = between(a, b, (0, n), k)?;
        let mut still = Vec::with_capacity(passed.len());
        for &p in passed.iter() {
            if inside(fixed, load, floor, at, p)? {
                still.push(p);
            }
        }
        *passed = still;
        let but: Vec<_> = passed.iter().map(|p| fixed.quads[*p]).collect();
        let (q, band) = outline_at(load, at, floor)?;
        if let Some(f) = fixed.hit_but(&q, band, &but) {
            let index = fixed
                .quads
                .iter()
                .position(|o| std::ptr::eq(o, f))
                .unwrap_or(usize::MAX);
            return Ok(Some((index, at)));
        }
    }
    Ok(None)
}

/// Whether the straight way out of `place` to `hands` is clear ([`meets`], from what the part is seated in): the
/// judgment of a straight set-in, which is that way the other way round.
pub fn straight(
    fixed: &Fixed,
    load: &Load,
    floor: i64,
    place: Pose,
    hands: Pose,
) -> Result<Option<(usize, Pose)>, Refusal> {
    let mut passed = seated_in(fixed, load, floor, place)?;
    meets(fixed, load, floor, place, hands, &mut passed)
}

/// The track of a part leaving its place ([`Ask`], [`Way`]). Else what blocked it; nothing is changed either way.
pub fn out(ask: &Ask) -> Result<Way, Box<Blocked>> {
    let (place, hands) = (ask.place, ask.hands);
    let level = |y: i64| {
        [
            (Vec3::new(place.0.x, y, place.0.z), place.1),
            (Vec3::new(hands.0.x, y, hands.0.z), hands.1),
        ]
    };
    let over = level((place.0.y + LIFT).max(hands.0.y));
    let under = level((place.0.y - LIFT).min(hands.0.y));
    let mut candidates = vec![
        (vec![hands], false),
        (vec![over[0], over[1], hands], false),
        (vec![under[0], under[1], hands], false),
    ];
    candidates.extend(ask.held.map(|held| (vec![held], true)));
    let mut blocked = Blocked {
        met: None,
        reach: None,
        pose: None,
    };
    let seated = match seated_in(ask.fixed, ask.load, ask.floor, place) {
        Ok(k) => k,
        Err(r) => {
            blocked.pose = Some(r);
            return Err(Box::new(blocked));
        }
    };
    'next: for (mut legs, held) in candidates {
        legs.dedup();
        if legs.first() == Some(&place) {
            legs.remove(0);
        }
        let mut from = place;
        let mut passed = seated.clone();
        for to in &legs {
            match meets(ask.fixed, ask.load, ask.floor, from, *to, &mut passed) {
                Ok(None) => {}
                Ok(Some(met)) => {
                    blocked.met.get_or_insert(met);
                    continue 'next;
                }
                Err(r) => {
                    blocked.pose.get_or_insert(r);
                    continue 'next;
                }
            }
            from = *to;
        }
        // On a straight leg a carrier who stands is farthest from its hold at one end or the other. The place itself
        // is the caller's to judge: its take or its put does.
        for at in &legs {
            if let Err(r) = (ask.reach)(*at) {
                blocked.reach.get_or_insert(r);
                continue 'next;
            }
        }
        return Ok(Way { legs, held });
    }
    Err(Box::new(blocked))
}

/// The track of a part going into its place: [`out`]'s the other way round, the poses its node goes through after
/// `hands`, the last one `place`. A part goes in from where its carry has it: [`Ask::held`] is not read.
pub fn into(ask: &Ask) -> Result<Vec<Pose>, Box<Blocked>> {
    let mut legs = out(&Ask { held: None, ..*ask })?.legs;
    legs.pop();
    legs.reverse();
    legs.push(ask.place);
    Ok(legs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::carry::HEIGHT;

    const FLOOR: i64 = 0;

    /// A 2 m board 20 mm thick, lying along x.
    fn board() -> Load {
        let mut l = Load::board();
        l.half.y = 10_000;
        l
    }

    fn at(x: i64, y: i64, z: i64) -> Pose {
        (Vec3::new(x, y, z), Quat::IDENTITY)
    }

    /// A box across the board's line (along z), `x` its middle, from `lo` to `hi` above the floor.
    fn rail(x: i64, [lo, hi]: [i64; 2]) -> ([[i64; 2]; 4], [i64; 2]) {
        (
            [
                [x + 45_000, 600_000],
                [x + 45_000, -600_000],
                [x - 45_000, -600_000],
                [x - 45_000, 600_000],
            ],
            [lo, hi],
        )
    }

    fn fixed(boxes: &[([[i64; 2]; 4], [i64; 2])]) -> Fixed {
        Fixed::with_heights(
            boxes.iter().map(|b| b.0).collect(),
            boxes.iter().map(|b| b.1).collect(),
        )
    }

    fn ask<'a>(
        fixed: &'a Fixed,
        load: &'a Load,
        place: Pose,
        hands: Pose,
        reach: &'a dyn Fn(Pose) -> Result<(), Refusal>,
    ) -> Ask<'a> {
        Ask {
            fixed,
            load,
            floor: FLOOR,
            place,
            hands,
            held: None,
            reach,
        }
    }

    fn legs(ask: &Ask) -> Result<Vec<Pose>, Box<Blocked>> {
        out(ask).map(|w| w.legs)
    }

    const ANY: &dyn Fn(Pose) -> Result<(), Refusal> = &|_| Ok(());

    #[test]
    fn a_part_with_nothing_under_it_comes_straight_to_hand() {
        // A board whose ends rest on two rails beyond its carriers' hands' way: nothing between it and their hands.
        let f = fixed(&[]);
        let l = board();
        let (place, hands) = (at(0, 1_910_000, 0), at(0, HEIGHT, 0));
        assert_eq!(legs(&ask(&f, &l, place, hands, ANY)), Ok(vec![hands]));
        assert_eq!(into(&ask(&f, &l, place, hands, ANY)), Ok(vec![place]));
    }

    #[test]
    fn a_part_on_two_rails_is_lifted_off_them_and_brought_down_beside_them() {
        // The board rests on two rails 1.8 to 1.9 m up (touching: its underside at 1.9 m). Its crew's hands are
        // 0.5 m to the side of the rails' ends, at carrying height: straight there it would cut through both rails.
        let f = fixed(&[
            rail(-700_000, [1_800_000, 1_900_000]),
            rail(700_000, [1_800_000, 1_900_000]),
        ]);
        let l = board();
        let (place, hands) = (at(0, 1_910_000, 0), at(0, HEIGHT, 1_300_000));
        let met = straight(&f, &l, FLOOR, place, hands).unwrap();
        assert!(met.is_some(), "the straight way meets a rail");
        let legs = legs(&ask(&f, &l, place, hands, ANY)).unwrap();
        assert_eq!(
            legs,
            vec![at(0, 1_930_000, 0), at(0, 1_930_000, 1_300_000), hands],
            "up 20 mm, across at that height, down"
        );
        // Every interval of the planned track is clear, and so is the same track going in.
        let mut from = place;
        for to in &legs {
            assert_eq!(
                meets(&f, &l, FLOOR, from, *to, &mut Vec::new()).unwrap(),
                None
            );
            from = *to;
        }
        assert_eq!(
            into(&ask(&f, &l, place, hands, ANY)).unwrap(),
            vec![at(0, 1_930_000, 1_300_000), at(0, 1_930_000, 0), place]
        );
    }

    #[test]
    fn a_part_fed_from_below_its_supports_is_blocked_and_the_box_met_is_named() {
        // Hands straight below the place: every candidate ends by passing through the rails.
        let f = fixed(&[
            rail(-700_000, [1_800_000, 1_900_000]),
            rail(700_000, [1_800_000, 1_900_000]),
        ]);
        let l = board();
        let (place, hands) = (at(0, 1_910_000, 0), at(0, HEIGHT, 0));
        let b = out(&ask(&f, &l, place, hands, ANY)).unwrap_err();
        let (k, met) = b.met.expect("a box is named");
        assert!(k < 2, "one of the two rails");
        assert!(met.0.y < 1_910_000, "met on the way down");
        assert_eq!(
            into(&ask(&f, &l, place, hands, ANY)).unwrap_err().met,
            b.met
        );
    }

    #[test]
    fn a_part_seated_inside_a_box_may_leave_it_and_not_come_back_through_it() {
        // A rail notched into a post's bounds: the board's end is 100 mm inside a tall box where it sits. Lowered
        // straight down it stays inside that box, which is not in its way; a second box below it is.
        let post = (
            [
                [1_100_000, 200_000],
                [1_100_000, -200_000],
                [900_000, -200_000],
                [900_000, 200_000],
            ],
            [0, 2_500_000],
        );
        let f = fixed(&[post]);
        let l = board();
        let (place, hands) = (at(0, 1_910_000, 0), at(0, HEIGHT, 0));
        assert_eq!(seated_in(&f, &l, FLOOR, place).unwrap(), vec![0]);
        assert_eq!(legs(&ask(&f, &l, place, hands, ANY)), Ok(vec![hands]));
        let f = fixed(&[post, rail(0, [1_400_000, 1_500_000])]);
        let b = out(&ask(&f, &l, place, hands, ANY)).unwrap_err();
        assert_eq!(b.met.map(|m| m.0), Some(1), "the box below, not the post");
        // Drawn clear of the post and then pushed back into it: the post counts once the part has left it.
        let mut passed = vec![0];
        let aside = at(-300_000, 1_910_000, 0);
        assert_eq!(
            meets(&f, &l, FLOOR, place, aside, &mut passed).unwrap(),
            None
        );
        assert!(passed.is_empty(), "clear of the post");
        let back = meets(&f, &l, FLOOR, aside, place, &mut passed).unwrap();
        assert_eq!(back.map(|m| m.0), Some(0));
    }

    #[test]
    fn a_part_whose_way_to_its_carriers_middle_is_blocked_is_held_off_it_straight_below_its_place()
    {
        // The crew's middle is 0.3 m to the side, where a post stands in the part's heights as carried; straight
        // down from its place nothing is in the way, and every carrier reaches it there.
        let post = (
            [
                [300_000, 500_000],
                [300_000, 400_000],
                [-300_000, 400_000],
                [-300_000, 500_000],
            ],
            [0, 1_950_000],
        );
        let f = fixed(&[post]);
        let l = board();
        let (place, hands) = (at(0, 1_910_000, 0), at(0, HEIGHT, 300_000));
        let below = at(0, HEIGHT, 0);
        let mut a = ask(&f, &l, place, hands, ANY);
        assert!(out(&a).is_err(), "no way to their middle");
        a.held = Some(below);
        assert_eq!(
            out(&a),
            Ok(Way {
                legs: vec![below],
                held: true
            })
        );
    }

    #[test]
    fn a_way_clear_of_material_but_out_of_reach_is_not_taken() {
        let f = fixed(&[
            rail(-700_000, [1_800_000, 1_900_000]),
            rail(700_000, [1_800_000, 1_900_000]),
        ]);
        let l = board();
        let (place, hands) = (at(0, 1_910_000, 0), at(0, HEIGHT, 1_300_000));
        // Nobody reaches the part once it is more than 0.7 m off its place on the plan.
        let reach = |p: Pose| match p.0.z > 700_000 && p.0.y > 1_500_000 {
            true => Err(Refusal {
                name: "part.grip-out-of-reach",
                detail: "a carrier".into(),
            }),
            false => Ok(()),
        };
        let b = out(&ask(&f, &l, place, hands, &reach)).unwrap_err();
        assert_eq!(b.reach.map(|r| r.name), Some("part.grip-out-of-reach"));
        assert!(b.met.is_some(), "and the straight way's box is still named");
    }

    #[test]
    fn a_cloth_between_two_rails_comes_out_past_them_not_through_them() {
        // Not a rack: a wide, thin cloth lying across two rails that stand higher than its carriers hold it, its
        // hands' place beyond one rail's end. The same rule: lifted off, across above the rails, down.
        let mut cloth = board();
        cloth.half = Vec3::new(1_500_000, 2_000, 1_000_000);
        cloth.half_length = 1_500_000;
        cloth.half_width = 1_000_000;
        let f = fixed(&[
            rail(-1_200_000, [0, 2_400_000]),
            rail(1_200_000, [0, 2_400_000]),
        ]);
        let (place, hands) = (at(0, 2_402_000, 0), at(0, HEIGHT, 1_700_000));
        assert!(straight(&f, &cloth, FLOOR, place, hands).unwrap().is_some());
        let legs = legs(&ask(&f, &cloth, place, hands, ANY)).unwrap();
        assert_eq!(legs.len(), 3);
        assert_eq!(legs[0].0.y, 2_422_000);
    }
}
