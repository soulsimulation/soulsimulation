//! #9142: a part handed between two levels that goes up in steps, and where its crew sets it off from.
//!
//! A way straight up beside a floor keeps the part as far from those who stand on that floor as its carriers stand from
//! it. A wide part is then held by both levels only from a narrow band of places, narrower than a walk's end is exact.
//! So where the way straight up is not held, it goes up in steps ([`up_in_steps`]):
//!
//! 1. up to just over its carriers' heads ([`Feed::over`]);
//! 2. in, level, as far as every carrier reaches its hold where it stands, and as far as the part is clear;
//! 3. up to its place's height, where members apart take it over;
//! 4. in, level, to its place, as every feed ends.
//!
//! Who holds it is judged at every tick by the rule of any feed ([`crate::held_way`]). A place to set it off from is
//! judged by that same rule ([`judged_from`]); one from where it is held also when the crew ends its walk as far off as a
//! walk may end comes before one with no such room. The places are looked through over ticks, as a straight set-in's are.
//!
//! What decides is the part's size, the reach of those who hold it and the opening: a crate handed onto a stage and a
//! sheet handed onto a floor go by it alike. Nothing here names a kind or a role.
use super::*;

pub(super) type Pose = (Vec3, Quat);
/// A leg's end, and when the node is there, µs after the way began.
pub(super) type Leg = (Pose, Micros);

/// How far short of its carriers' reach, and of what it would meet, the step in ends, µm.
const SPARE: i64 = 10_000;
/// How finely the end of the step in is found, µm.
const FINE: i64 = 5_000;
/// The least step in worth taking, µm: less gives those above nothing.
const LEAST: i64 = 50_000;

/// The node's pose at `at` on a track from `from` (its pose and when it sets off) along `turns`.
pub(super) fn on_legs(from: Leg, turns: &[Leg], at: Micros) -> R<Pose> {
    let mut last = from;
    for (n, turn) in turns.iter().enumerate() {
        if at <= turn.1 || n + 1 == turns.len() {
            return between(last.0, turn.0, (last.1, turn.1), at);
        }
        last = *turn;
    }
    Ok(last.0)
}

/// Whether a way up in steps may do what the way straight up was refused for: too few hold it there, or it leaves its
/// carriers' reach, and there are members apart to take it over.
pub(super) fn may_help<T>(why: &Refusal, feed: &Feed<T>) -> bool {
    let held = [crate::held_way::UNHELD, "part.grip-out-of-reach"];
    !feed.apart.is_empty() && held.contains(&why.name)
}

/// The farthest `d` up to `far`, µm, that `good` holds at, every lesser one good too; None when it is not at 0.
fn farthest(far: i64, good: &dyn Fn(i64) -> bool) -> Option<i64> {
    if good(far) {
        return Some(far);
    }
    if !good(0) {
        return None;
    }
    let (mut in_, mut out) = (0, far);
    while out - in_ > FINE {
        let middle = in_ + (out - in_) / 2;
        match good(middle) {
            true => in_ = middle,
            false => out = middle,
        }
    }
    Some(in_)
}

/// The node `d` µm in from over `from` toward `to`, at `to`'s height.
fn level(from: Pose, to: Pose, d: i64) -> Pose {
    let via = (Vec3::new(from.0.x, to.0.y, from.0.z), from.1);
    let far = i64::try_from(on_plan(via.0, to.0)).unwrap_or(i64::MAX);
    between(via, to, (0, far), d).unwrap_or(to)
}

/// `p` squared up to the place `to`: turned as it is seated, and on the line through its place along that one of its two
/// sides it goes in along. None where it is farther off that line than the spots it is set off from lie apart
/// ([`ABOUT_STEP`]): it goes in cornerwise. A walk's end off its spot is far less, so the last few millimetres of one never
/// decide whether a part goes in.
fn squared(p: Pose, to: Pose) -> Option<Pose> {
    let (x, z) = (i128::from(p.0.x - to.0.x), i128::from(p.0.z - to.0.z));
    let on_line = |side: Vec3| {
        let side = to.1.rotate(side).ok()?;
        let (u, v) = (i128::from(side.x), i128::from(side.z));
        let (along, long) = (u * x + v * z, u * u + v * v);
        let far = |a: i128| i64::try_from((along * a).checked_div(long)?).ok();
        Some(Vec3::new(to.0.x + far(u)?, p.0.y, to.0.z + far(v)?))
    };
    let sides = [Vec3::new(1 << 20, 0, 0), Vec3::new(0, 0, 1 << 20)];
    let on = sides.into_iter().filter_map(on_line);
    let on = on.min_by_key(|on| on_plan(p.0, *on))?;
    (on_plan(p.0, on) <= i128::from(ABOUT_STEP)).then_some((on, to.1))
}

/// How high its carriers take a part they hold at `from` over their heads, and how far in from there every one of them
/// reaches it, by their reach alone. None where they take it over no head, or that is no lower than its place.
fn over_heads<T>(carriers: &[Carrier], from: Pose, to: Pose, feed: &Feed<T>) -> Option<(i64, i64)> {
    let high = (feed.over)(carriers, from.1)?.max(from.0.y);
    if high >= to.0.y || out_of_reach(carriers, from).is_err() {
        return None;
    }
    let far = i64::try_from(on_plan(from.0, to.0)).unwrap_or(i64::MAX);
    let reached = |d: i64| {
        let p = level(from, to, d);
        out_of_reach(carriers, (Vec3::new(p.0.x, high, p.0.z), p.1)).is_ok()
    };
    Some((high, farthest(far, &reached).map_or(0, |d| d - SPARE)))
}

/// The legs of a way up in steps (the module's 1 to 3) for a part whose crew holds it at `from`, to where it goes level
/// into its place `to`. Swept, that last way too. Refused with none where the carriers cannot step it in or nobody apart
/// reaches it there; with a reason and the leg it is of where its way in from there is blocked.
#[allow(clippy::type_complexity)]
pub(super) fn up_in_steps<T>(
    t: &T,
    carriers: &[Carrier],
    from: Pose,
    to: Pose,
    feed: &Feed<T>,
) -> Result<Vec<Leg>, Option<(Refusal, [Pose; 2])>> {
    let clear = |a: Pose, b: Pose| (feed.clear)(t, a, b);
    let Some((high, step)) = over_heads(carriers, from, to, feed) else {
        return Err(None);
    };
    let on = |d: i64| level(from, to, d);
    let low = |p: Pose| (Vec3::new(p.0.x, high, p.0.z), p.1);
    let up = (Vec3::new(from.0.x, high, from.0.z), from.1);
    // Members apart have to reach it where the step can end: asked before anything is swept.
    if step < LEAST || !taken_over(feed, on(step)) || clear(from, up).is_err() {
        return Err(None);
    }
    // Where a step in on the line `on` ends, as far in as it is clear and in its carriers' reach.
    let steps_in = |on: &dyn Fn(i64) -> Option<Pose>| {
        let free = |d: i64| {
            on(d).is_some_and(|p| {
                out_of_reach(carriers, low(p)).is_ok()
                    && clear(up, low(p)).is_ok()
                    && clear(low(p), p).is_ok()
            })
        };
        let step = match free(step) {
            true => step,
            false => farthest(step, &free).map_or(0, |d| d - SPARE),
        };
        (step >= LEAST).then(|| on(step)).flatten()
    };
    let Some(mut there) = steps_in(&|d| Some(on(d))) else {
        return Err(None);
    };
    if let Err(blocked) = clear(there, to) {
        // As a way straight up is ([`fed_up`]), it is squared up on its first legs then: what its carriers stand off by
        // is what it would go into a thing right beside its place by.
        let off = squared(there, to).is_some_and(|p| p != there);
        let square = off.then(|| steps_in(&|d| squared(on(d), to))).flatten();
        let square = square.filter(|p| clear(*p, to).is_ok());
        let Some(square) = square else {
            return Err((blocked.name == WAY_BLOCKED).then_some((blocked, [there, to])));
        };
        there = square;
    }
    let mut at = 0;
    let mut here = from;
    let mut legs = Vec::new();
    for end in [up, low(there), there] {
        if end != here {
            at += set_in_time(dist(here.0, end.0));
            legs.push((end, at));
        }
        here = end;
    }
    Ok(legs)
}

/// Whether a crew that holds its part as `carriers` do with its node at `from` would have it held the whole way into its
/// place `to` if it stood about `at` as it stands about its node now: every carrier on ground it can stand on, every leg
/// clear, enough holding it at every tick. A pure question: it reads the tree and moves nothing.
pub(crate) fn holds_from<T>(
    t: &T,
    carriers: &[Carrier],
    (from, at, to): (Pose, Vec3, Pose),
    feed: &Feed<T>,
    under: Under,
) -> bool {
    let at = (at, to.1);
    carriers_at(carriers, from, at).is_ok_and(|crew| {
        crew.iter().all(|c| (feed.walk)(t, c.body, c.feet, c.feet))
            && fed_stating(t, &crew, at, to, feed, under, &mut None).is_ok()
    })
}

/// The places a crew is sent to with a part to hand up: those [`fed_from`] tries, then those all round the place,
/// nearest the crew first.
pub(super) fn places<T>(from: Vec3, to: Pose, feed: &Feed<T>) -> Vec<[i64; 2]> {
    let along = starts_along(from, to, feed).map(|(p, ..)| [p.x, p.z]);
    along.chain(spots_about(from, to.0, feed.most)).collect()
}

/// Whether the part is held the whole way from a node at `at` ([`holds_from`]): none where it is not, else whether it is
/// also with the crew a walk's end off to any side. One held with no such room is told of only for `any`. Who would hold
/// it is asked first, as if nothing were in its way: a sweep reads the ground and costs far more, and `swept` counts the
/// ways it was asked of.
pub(super) fn judged_from<T>(
    t: &T,
    carriers: &[Carrier],
    (from, at, to): (Pose, Vec3, Pose),
    feed: &Feed<T>,
    under: Under,
    any: bool,
    swept: &mut usize,
) -> Option<bool> {
    const OFF: i64 = skills::route::AT_SPOT;
    let unswept = Feed {
        clear: &|_, _, _| Ok(()),
        ..*feed
    };
    let asked = |p: Vec3, feed: &Feed<T>| holds_from(t, carriers, (from, p, to), feed, under);
    let off = [(OFF, 0), (-OFF, 0), (0, OFF), (0, -OFF)]
        .map(|(x, z)| Vec3::new(at.x + x, at.y, at.z + z));
    if !asked(at, &unswept) {
        return None;
    }
    let room = off.iter().all(|p| asked(*p, &unswept));
    if !room && !any {
        return None;
    }
    let mut held = |p: Vec3| {
        *swept += 1;
        asked(p, feed)
    };
    held(at).then(|| room && off.iter().all(|p| held(*p)))
}

/// What a refused put says where members apart are there to take the part over and no place holds it with them where
/// they stand. [`where_to_stand`] is its next step.
pub const UNHELD_FROM: &str = "it is held the whole way from no place beside it";

/// A place beside a slot that is clear to put the part in from, whoever holds it on the way: straight or cornerwise off
/// the slot as it is turned (a skew sends a part through what stands beside its slot), on the side nearest the crew that
/// is not blocked, and as near the slot as the crew can stand there. None where every side is blocked. It sweeps each
/// side once, from as far out as a feed goes, then one side's places inward.
pub(super) fn clear_place<T>(
    t: &T,
    carriers: &[Carrier],
    (from, to): (Pose, Pose),
    feed: &Feed<T>,
) -> Option<Vec3> {
    let axis = to.1.rotate(Vec3::new(1 << 20, 0, 0)).ok()?;
    let (ax, az) = (i128::from(axis.x), i128::from(axis.z));
    let (x, z) = (i128::from(from.0.x - to.0.x), i128::from(from.0.z - to.0.z));
    // Each side: how far out on its way the crew is, that way on the plan, and its length.
    let mut sides: Vec<(i128, [i128; 2], i128)> = [-1, 0, 1]
        .into_iter()
        .flat_map(|c| [-1, 0, 1].map(|s| [c * ax - s * az, s * ax + c * az]))
        .filter_map(|[u, v]| {
            let long = (u * u + v * v).isqrt();
            (long > 0).then(|| ((u * x + v * z) / long, [u, v], long))
        })
        .collect();
    sides.sort_by_key(|side| std::cmp::Reverse(side.0));
    let spot = |(_, [u, v], long): (i128, [i128; 2], i128), d: i64| {
        let k = |a: i128| i64::try_from(a * i128::from(d) / long).unwrap_or(0);
        Vec3::new(to.0.x + k(u), from.0.y, to.0.z + k(v))
    };
    let clear = |p: Vec3| legs_clear(t, p, to, feed);
    let good = |p: Vec3| {
        let crew = carriers_at(carriers, from, (p, to.1));
        let stands = |c: &Carrier| (feed.walk)(t, c.body, c.feet, c.feet);
        crew.is_ok_and(|crew| crew.iter().all(stands)) && clear(p)
    };
    sides
        .into_iter()
        .filter(|side| clear(spot(*side, feed.most)))
        .find_map(|side| {
            let inward = (1..=feed.most / ABOUT_STEP).rev();
            inward
                .map(|n| spot(side, n * ABOUT_STEP))
                .skip_while(|p| !good(*p))
                .take_while(|p| good(*p))
                .last()
        })
}

/// What those apart from the crew are told to do where no place holds the part with them where they stand: as many as
/// its crew within reach of its grips from where it comes up on their level, set off from about `at`, to its slot. Where
/// it comes up its grips are named: those nearest the slot, one no carrier holds before another. The next step of the
/// put's refusal.
pub(super) fn where_to_stand<T>(
    carriers: &[Carrier],
    (from, at, to): (Pose, Vec3, Pose),
    feed: &Feed<T>,
) -> String {
    let named = first_grips(carriers, (from, at, to), feed)
        .iter()
        .map(|p| format!("x={} z={}", p.x / 1000, p.z / 1000))
        .collect::<Vec<_>>();
    let first = match named.is_empty() {
        true => "from where it comes up".to_owned(),
        false => format!("by {} mm, then on", named.join(" and ")),
    };
    format!(
        "; next: those apart stand on its slot's level, hands free, {} at a time (1 once it rests) within {} mm of its \
         grips: {first} to its slot",
        carriers.len(),
        GRIP_REACH / 1000,
    )
}

/// Where the grips are that those on the level a part comes to take first ([`where_to_stand`]), as many as its crew.
fn first_grips<T>(
    carriers: &[Carrier],
    (from, at, to): (Pose, Vec3, Pose),
    feed: &Feed<T>,
) -> Vec<Vec3> {
    let at = (at, to.1);
    let Ok(crew) = carriers_at(carriers, from, at) else {
        return Vec::new();
    };
    let step = over_heads(&crew, at, to, feed).map_or(0, |(_, step)| step.max(0));
    let node = level(at, to, step);
    let mut grips: Vec<(bool, i128, Vec3)> = feed
        .grips
        .iter()
        .filter_map(|g| {
            let p = node.0.plus(node.1.rotate(g.at).ok()?).ok()?;
            Some((!g.by.is_empty(), on_plan(p, to.0), p))
        })
        .collect();
    grips.sort_by_key(|g| (g.0, g.1));
    grips.truncate(carriers.len());
    grips.into_iter().map(|g| g.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held_way::{Grip, Stands, UNHELD};
    use replica::ids::Scope;

    const MM: i64 = 1_000;
    const REACH: i64 = 2_060 * MM;
    /// A stage 2.4 m up whose edge runs along x at z 0.3 m.
    const STAGE: i64 = 2_400 * MM;
    const EDGE: i64 = 300 * MM;
    /// A crate 1.0 by 0.4 by 0.4 m, its grips 0.2 m up at the corners of its long sides.
    const CORNERS: [(i64, i64); 4] = [(-500, -200), (500, -200), (-500, 200), (500, 200)];

    fn id(n: u64) -> Id {
        Id::new(Scope([0x32; 16]), n).unwrap()
    }

    fn grip(k: usize) -> Vec3 {
        Vec3::new(CORNERS[k].0 * MM, 200 * MM, CORNERS[k].1 * MM)
    }

    /// The two who carry it by the side away from the stage, 0.4 m behind their grips, its node at `z`.
    fn below(z: i64) -> [Carrier; 2] {
        [0, 1].map(|k| Carrier {
            body: id(k as u64 + 1),
            feet: Vec3::new(CORNERS[k].0 * MM, 0, z - 600 * MM),
            more: 0,
            reach: REACH,
            grip: grip(k),
            hands: None,
        })
    }

    /// The crate put onto the stage from `z`, two on the stage 0.34 m back from its edge: carried over heads 1.8 m up at
    /// least where `over`, the opening over the stage as deep as `deep` lets its far side go.
    fn put<A>(over: bool, deep: i64, ask: impl FnOnce(&Feed<()>, (Vec3, Quat)) -> A) -> A {
        put_beside(over, deep, i64::MAX, ask)
    }

    /// As [`put`], with another crate on the stage beside the place, from x `beside` on, as far back as this one goes.
    fn put_beside<A>(
        over: bool,
        deep: i64,
        beside: i64,
        ask: impl FnOnce(&Feed<()>, (Vec3, Quat)) -> A,
    ) -> A {
        let stands = [2, 3].map(|k| Stands {
            body: id(k as u64 + 1),
            feet: Vec3::new(CORNERS[k].0 * MM, STAGE, EDGE + 340 * MM),
            more: 0,
            reach: REACH,
            spare: 2,
        });
        let grips = [0, 1, 2, 3].map(|k| Grip {
            at: grip(k),
            hands: None,
            needs: 2,
            by: Vec::new(),
        });
        let clear = |_: &(), a: (Vec3, Quat), b: (Vec3, Quat)| {
            let far = a.0.z.max(b.0.z) + 200 * MM;
            // A corner of it in the other crate, by more than a turn is rounded off by.
            let into = |p: (Vec3, Quat)| {
                (0..CORNERS.len()).any(|k| {
                    let c = p.0.plus(p.1.rotate(grip(k)).unwrap()).unwrap();
                    c.z > 400 * MM && c.x > beside.saturating_add(10)
                })
            };
            let beside = (0..=40).any(|k| into(between(a, b, (0, 40), k).unwrap()));
            let meets = (a.0.y.min(b.0.y) < STAGE && far > EDGE) || far > deep || beside;
            match meets {
                true => Err(way_blocked(None, "would pass through the stage".to_owned()).refusal),
                false => Ok(()),
            }
        };
        let high = |_: &[Carrier], _: Quat| over.then_some(1_800 * MM);
        let feed = Feed::<()> {
            load: None,
            most: 3_000 * MM,
            half_length: 500 * MM,
            place: 0,
            clear: &clear,
            straight: &|_, _, _| Ok(()),
            planned: &|_, _, _, _| None,
            meets: &|_, _, _| false,
            bears: &|_, _| false,
            walk: &|_, _, a, b| a == b,
            radius: &|_| 300,
            apart: &stands,
            grips: &grips,
            over: &high,
            into: &|_, _, _| false,
            reads: &|_| Reads {
                fixed: None,
                ground: 0,
                carriers: Vec::new(),
            },
        };
        ask(&feed, (Vec3::new(0, STAGE, 600 * MM), Quat::IDENTITY))
    }

    fn hands(z: i64) -> (Vec3, Quat) {
        (Vec3::new(0, 850 * MM, z), Quat::IDENTITY)
    }

    /// A crate handed onto a stage from 0.8 m off its edge: straight up, those on the stage never reach it before the two
    /// below let go. Up in steps they do, and it is held at every tick.
    #[test]
    fn a_crate_goes_up_in_steps_onto_a_stage_out_of_reach_straight_up() {
        let from = hands(-500 * MM);
        let crew = below(-500 * MM);
        let straight = put(false, i64::MAX, |f, to| fed(&(), &crew, from, to, f));
        let why = straight.expect_err("not straight up");
        assert!(
            [UNHELD, "part.grip-out-of-reach"].contains(&why.name),
            "{why}"
        );
        let f = put(true, i64::MAX, |f, to| fed(&(), &crew, from, to, f)).expect("in steps");
        println!("{f:?}");
        let [(up, t1), (over, t2)] = f.before[..] else {
            panic!("two turns before it rises: {f:?}");
        };
        assert_eq!(
            up.0,
            Vec3::new(0, 1_800 * MM, -500 * MM),
            "over their heads"
        );
        // 0.4 m behind their grips, with 0.7 m of reach on the plan: 0.3 m in, less what is spared.
        let step = over.0.z - up.0.z;
        assert!((280 * MM..=290 * MM).contains(&step), "{step}");
        assert_eq!(f.via.0, Vec3::new(0, STAGE, over.0.z), "and up from there");
        assert!(0 < t1 && t1 < t2 && t2 < f.rise, "one after the other");
        assert_eq!(f.takes.len(), 2);
        let last_let = f.lets.iter().map(|l| l.1).min().unwrap();
        assert!(f.takes.iter().all(|t| t.2 < last_let && t.3.is_none()));
    }

    /// Another crate lies right beside its place, edge to edge, and its crew holds it a little off the line it goes in
    /// on: it is squared up to its place before it goes in, and goes in along the other and not into it. With room
    /// beside it goes in as it is held.
    #[test]
    fn what_is_held_a_little_off_goes_in_right_beside_another() {
        let ways = |x: i64, turn: i64, beside: i64| {
            let from = (
                Vec3::new(x, 850 * MM, -500 * MM),
                Quat::from_yaw_mdeg(turn).unwrap(),
            );
            let crew = below(-500 * MM);
            put_beside(true, i64::MAX, beside, |f, to| {
                up_in_steps(&(), &crew, from, to, f)
            })
        };
        let edge = 500 * MM;
        for turn in [0, 500, -500] {
            let legs = ways(8 * MM, turn, edge).expect("it goes in");
            let there = legs[legs.len() - 1].0;
            assert_eq!(
                (there.0.x, there.1),
                (0, Quat::IDENTITY),
                "{turn}: {legs:?}"
            );
            assert_eq!(legs.len(), 3, "up, in and up: {legs:?}");
            let free = ways(8 * MM, turn, i64::MAX).expect("it goes in");
            assert_ne!(free[free.len() - 1].0.0.x, 0, "{turn}: {free:?}");
        }
        // One that takes up some of its place stops it all the same, and one far off its line is not moved over.
        for x in [60 * MM, 200 * MM] {
            let legs = ways(x, 0, edge).expect("it is moved over");
            assert_eq!(legs[legs.len() - 1].0.0.x, 0, "{x}: {legs:?}");
        }
        for (x, beside) in [(8 * MM, edge - 5 * MM), (300 * MM, edge)] {
            let (why, _) = ways(x, 0, beside).expect_err("blocked").expect("by what");
            assert_eq!(why.name, WAY_BLOCKED);
        }
    }

    /// Those apart are told to stand where the crate comes up at the stage: its far side's grips, which nobody below
    /// holds, as far in as those below reach. Those who stand there now are near enough, those 1.5 m farther back are not.
    #[test]
    fn those_apart_are_told_where_it_comes_up() {
        let from = hands(-1_900 * MM);
        let crew = below(-1_900 * MM);
        put(true, i64::MAX, |f, to| {
            let at = clear_place(&(), &crew, (from, to), f).expect("a clear side");
            assert_eq!(at.x, 0, "on the side the crew is on: {at:?}");
            let ask = (from, at, to);
            let first = first_grips(&crew, ask, f);
            println!("{first:?} {}", where_to_stand(&crew, ask, f));
            assert_eq!(first.len(), 2, "as many as carry it");
            for p in &first {
                let near = |a: &Stands| on_plan(a.feet, *p) <= i128::from(GRIP_REACH);
                assert!(f.apart.iter().any(near), "{p:?}");
                let back = |a: &Stands| Stands {
                    feet: Vec3::new(a.feet.x, a.feet.y, a.feet.z + 1_500 * MM),
                    ..*a
                };
                assert!(!f.apart.iter().map(back).any(|a| near(&a)), "{p:?}");
            }
            let words = where_to_stand(&crew, ask, f);
            let named = format!("x={} z={}", first[0].x / MM, first[0].z / MM);
            assert!(
                words.starts_with("; next: ") && words.contains(&named),
                "{words}"
            );
            let whole = format!("{UNHELD_FROM}{words}");
            assert!(whole.len() <= replica::intents::DETAIL_MOST, "{whole}");
        });
    }

    /// Where the opening is too shallow, no side is clear: nobody is told to stand elsewhere for it.
    #[test]
    fn a_blocked_opening_has_no_clear_place() {
        let from = hands(-1_900 * MM);
        let crew = below(-1_900 * MM);
        let p = put(true, 700 * MM, |f, to| {
            clear_place(&(), &crew, (from, to), f)
        });
        assert_eq!(p, None);
    }

    /// Where the opening over the stage is too shallow for it, the part is refused by that name, however it goes up.
    #[test]
    fn an_opening_too_small_is_refused_as_a_blocked_way() {
        for z in [-500, -250] {
            let (from, crew) = (hands(z * MM), below(z * MM));
            let r = put(true, 700 * MM, |f, to| fed(&(), &crew, from, to, f));
            assert_eq!(r.expect_err("too shallow").name, WAY_BLOCKED, "from {z}");
        }
    }

    /// The place named to set it off from holds it the whole way, also with its crew a walk's end off to any side.
    #[test]
    fn a_place_to_set_it_off_from_has_room_for_a_walks_end() {
        const OFF: i64 = skills::route::AT_SPOT;
        let from = hands(-1_900 * MM);
        let crew = below(-1_900 * MM);
        put(true, i64::MAX, |f, to| {
            let judged = |at: [i64; 2]| {
                let p = Vec3::new(at[0], from.0.y, at[1]);
                let ask = (from, p, to);
                let room = judged_from(&(), &crew, ask, f, NOBODY_UNDER, false, &mut 0);
                (room == Some(true)).then_some(p)
            };
            let p = places(from.0, to, f).into_iter().find_map(judged);
            let p = p.expect("a place");
            println!("{p:?}");
            for (x, z) in [(0, 0), (OFF, 0), (-OFF, 0), (0, OFF), (0, -OFF)] {
                let at = Vec3::new(p.x + x, p.y, p.z + z);
                assert!(holds_from(&(), &crew, (from, at, to), f, NOBODY_UNDER));
            }
        });
    }

    #[test]
    fn a_track_goes_from_turn_to_turn() {
        let at = |y: i64| (Vec3::new(0, y, 0), Quat::IDENTITY);
        let turns = [(at(10), 100), (at(30), 200)];
        let y = |t| on_legs((at(0), 0), &turns, t).unwrap().0.y;
        assert_eq!(
            [-5, 0, 50, 100, 150, 200, 900].map(y),
            [0, 0, 5, 10, 20, 30, 30]
        );
    }
}
